//! Runs extract and compress tasks one after another on a worker thread.
use crate::error::Failure;
use serde::{Deserialize, Serialize};
use sevenzip::{path as safe, *};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Loaded once, on first use.
pub fn engine() -> std::result::Result<&'static Engine, Failure> {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    if let Some(e) = ENGINE.get() {
        return Ok(e);
    }
    let dll = std::env::current_exe()?.with_file_name("7z.dll");
    #[cfg(test)]
    let dll = if dll.exists() { dll } else { Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\vendor\\7zip\\7z.dll") };
    let loaded = Engine::load(&dll)?;
    Ok(ENGINE.get_or_init(|| loaded))
}

pub type SharedArchive = Arc<Mutex<Archive>>;

pub enum Task {
    /// Smart: a folder is created only when the archive holds several top-level items.
    Extract { archive: PathBuf, base: PathBuf, always_folder: bool, opened: Option<SharedArchive> },
    /// Chosen items, placed directly in `dest`.
    ExtractItems { name: String, opened: SharedArchive, zone: Option<Vec<u8>>, indices: Vec<u32>, strip: usize, dest: PathBuf },
    Compress { inputs: Vec<PathBuf>, target: PathBuf, options: CreateOptions },
}

impl Task {
    fn name(&self) -> String {
        let path = match self {
            Task::Extract { archive, .. } => archive,
            Task::ExtractItems { name, .. } => return name.clone(),
            Task::Compress { target, .. } => target,
        };
        path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Extract,
    Compress,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum ItemState {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Serialize, Clone, Debug)]
pub struct Item {
    pub name: String,
    pub state: ItemState,
    pub error: Option<Failure>,
    /// What to show in Explorer when done.
    pub output: Option<PathBuf>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Prompt {
    Password { archive: String, wrong: bool },
    Conflict { name: String, folder: String, old_size: u64, old_modified: Option<u64>, new_size: u64, new_modified: Option<u64> },
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    Overwrite,
    Skip,
    KeepBoth,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Answer {
    Password { password: String },
    Conflict { choice: Choice, all: bool },
}

#[derive(Serialize, Clone)]
pub struct Asked {
    id: u32,
    prompt: Prompt,
}

#[derive(Default)]
struct Question {
    next_id: u32,
    asked: Option<Asked>,
    answer: Option<Answer>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    id: u32,
    kind: Kind,
    percent: f64,
    current: String,
    items: Vec<Item>,
    finished: bool,
    cancelled: bool,
    asked: Option<Asked>,
}

pub struct Job {
    id: u32,
    kind: Kind,
    progress: Mutex<Arc<Progress>>,
    items: Mutex<Vec<Item>>,
    question: Mutex<Question>,
    answered: Condvar,
    cancelled: AtomicBool,
    finished: Mutex<bool>,
    done: Condvar,
}

impl Job {
    pub fn start(tasks: Vec<Task>) -> Arc<Self> {
        let kind = match tasks.first() {
            Some(Task::Compress { .. }) => Kind::Compress,
            _ => Kind::Extract,
        };
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);
        let job = Arc::new(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            kind,
            progress: Mutex::default(),
            items: Mutex::new(
                tasks
                    .iter()
                    .map(|t| Item { name: t.name(), state: ItemState::Waiting, error: None, output: None })
                    .collect(),
            ),
            question: Mutex::default(),
            answered: Condvar::new(),
            cancelled: false.into(),
            finished: Mutex::new(false),
            done: Condvar::new(),
        });
        let worker = job.clone();
        std::thread::spawn(move || worker.run(tasks));
        job
    }

    fn run(self: Arc<Self>, tasks: Vec<Task>) {
        // Other instances look for this before installing an update.
        let _marker = crate::sys::JobMarker::new();
        let mut last_password = None;
        let conflict_choice = Arc::new(Mutex::new(None));
        for (i, task) in tasks.into_iter().enumerate() {
            if self.is_cancelled() {
                self.items.lock().unwrap()[i].state = ItemState::Cancelled;
                continue;
            }
            let progress = Arc::new(Progress::default());
            *self.progress.lock().unwrap() = progress.clone();
            // `cancel` may have run between the check and the swap.
            if self.is_cancelled() {
                progress.cancel();
            }
            self.items.lock().unwrap()[i].state = ItemState::Running;

            let work = std::panic::AssertUnwindSafe(|| {
                self.run_task(task, &progress, &mut last_password, &conflict_choice)
            });
            let result = std::panic::catch_unwind(work).unwrap_or_else(|_| Err(Failure::new("failed")));

            let item = &mut self.items.lock().unwrap()[i];
            match result {
                Ok((output, error)) => {
                    item.state = if error.is_some() { ItemState::Failed } else { ItemState::Done };
                    item.output = Some(output);
                    item.error = error;
                }
                Err(e) if e.code == "cancelled" => {
                    item.state = ItemState::Cancelled;
                    self.cancel();
                }
                Err(e) => {
                    item.state = ItemState::Failed;
                    item.error = Some(e);
                }
            }
        }
        *self.finished.lock().unwrap() = true;
        self.done.notify_all();
        #[cfg(feature = "bench")]
        crate::bench::mark("job done");
    }

    fn run_task(
        self: &Arc<Self>,
        task: Task,
        progress: &Arc<Progress>,
        last_password: &mut Option<String>,
        choice: &Arc<Mutex<Option<Choice>>>,
    ) -> std::result::Result<(PathBuf, Option<Failure>), Failure> {
        match task {
            Task::Compress { inputs, target, options } => {
                let made = engine()?.create_archive(&target, &inputs, &options, progress.clone())?;
                Ok((made, None))
            }
            Task::Extract { archive: file, base, always_folder, opened } => {
                let opened = match opened {
                    Some(a) => a,
                    None => Arc::new(Mutex::new(self.open(&file, progress, last_password)?)),
                };
                let mut archive = opened.lock().unwrap();
                self.ensure_password(&mut archive, &file, progress, last_password)?;

                let single = !always_folder && archive.has_single_root();
                let dest = if single { base.clone() } else { safe::create_unique_dir(&base.join(folder_name(&file)))? };
                let options = ExtractOptions {
                    zone: crate::sys::read_zone(&file),
                    on_conflict: Some(self.conflict_handler(choice)),
                    ..Default::default()
                };
                let result = archive.extract(&dest, &options, progress.clone());
                if !single && !matches!(&result, Ok(r) if r.files > 0) {
                    // Only succeeds when nothing was written.
                    let _ = std::fs::remove_dir(&dest);
                }
                let report = result?;
                let shown = if single { first_root(&archive).map_or(base, |r| dest.join(r)) } else { dest };
                Ok((shown, Failure::from_report(&report)))
            }
            Task::ExtractItems { name, opened, zone, indices, strip, dest } => {
                let mut archive = opened.lock().unwrap();
                self.ensure_password(&mut archive, Path::new(&name), progress, last_password)?;
                let options = ExtractOptions {
                    indices: Some(indices),
                    strip,
                    zone,
                    on_conflict: Some(self.conflict_handler(choice)),
                };
                let report = archive.extract(&dest, &options, progress.clone())?;
                Ok((dest, Failure::from_report(&report)))
            }
        }
    }

    fn open(
        &self,
        file: &Path,
        progress: &Arc<Progress>,
        last_password: &mut Option<String>,
    ) -> std::result::Result<Archive, Failure> {
        let mut options = OpenOptions { progress: progress.clone(), ..Default::default() };
        let mut asked = false;
        loop {
            match engine()?.open(file, &options) {
                Ok(a) => {
                    if options.password.is_some() {
                        *last_password = options.password;
                    }
                    return Ok(a);
                }
                Err(Error::PasswordRequired) if last_password.is_some() => options.password = last_password.clone(),
                Err(Error::PasswordRequired | Error::WrongPassword) => {
                    options.password = Some(self.ask_password(file, asked)?);
                    asked = true;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    fn ensure_password(
        &self,
        archive: &mut Archive,
        file: &Path,
        progress: &Arc<Progress>,
        last_password: &mut Option<String>,
    ) -> std::result::Result<(), Failure> {
        if !archive.needs_password() {
            return Ok(());
        }
        let mut candidate = last_password.clone();
        let mut asked = false;
        loop {
            let password = match candidate.take() {
                Some(p) => p,
                None => {
                    let p = self.ask_password(file, asked)?;
                    asked = true;
                    p
                }
            };
            archive.set_password(Some(password.clone()));
            match archive.check_password(progress.clone()) {
                Ok(true) => {
                    *last_password = Some(password);
                    return Ok(());
                }
                Ok(false) => archive.set_password(None),
                Err(e) => {
                    archive.set_password(None);
                    return Err(e.into());
                }
            }
        }
    }

    fn ask_password(&self, file: &Path, wrong: bool) -> std::result::Result<String, Failure> {
        let archive = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match self.ask(Prompt::Password { archive, wrong }) {
            Some(Answer::Password { password }) => Ok(password),
            _ => Err(Failure::new("cancelled")),
        }
    }

    fn conflict_handler(
        self: &Arc<Self>,
        remembered: &Arc<Mutex<Option<Choice>>>,
    ) -> Arc<dyn Fn(&Conflict) -> Decision + Send + Sync> {
        let (job, remembered) = (self.clone(), remembered.clone());
        Arc::new(move |c| {
            let known = *remembered.lock().unwrap();
            let choice = match known {
                Some(c) => c,
                None => {
                    let text = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
                    let prompt = Prompt::Conflict {
                        name: text(c.path.file_name()),
                        folder: text(c.path.parent().and_then(Path::file_name)),
                        old_size: c.old_size,
                        old_modified: c.old_modified.and_then(millis),
                        new_size: c.new_size,
                        new_modified: c.new_modified.and_then(millis),
                    };
                    match job.ask(prompt) {
                        Some(Answer::Conflict { choice, all }) => {
                            if all {
                                *remembered.lock().unwrap() = Some(choice);
                            }
                            choice
                        }
                        _ => return Decision::Cancel,
                    }
                }
            };
            match choice {
                Choice::Overwrite => Decision::Overwrite,
                Choice::Skip => Decision::Skip,
                Choice::KeepBoth => Decision::KeepBoth,
            }
        })
    }

    /// Blocks the worker until the UI answers. `None` means the job was cancelled.
    fn ask(&self, prompt: Prompt) -> Option<Answer> {
        let mut q = self.question.lock().unwrap();
        q.next_id += 1;
        q.asked = Some(Asked { id: q.next_id, prompt });
        q.answer = None;
        loop {
            if self.is_cancelled() {
                q.asked = None;
                return None;
            }
            if let Some(a) = q.answer.take() {
                q.asked = None;
                return Some(a);
            }
            q = self.answered.wait(q).unwrap();
        }
    }

    pub fn answer(&self, id: u32, answer: Answer) {
        let mut q = self.question.lock().unwrap();
        if q.asked.as_ref().is_some_and(|a| a.id == id) {
            q.answer = Some(answer);
            self.answered.notify_all();
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.progress.lock().unwrap().cancel();
        // Taking the lock first means a worker about to wait cannot miss this.
        drop(self.question.lock().unwrap());
        self.answered.notify_all();
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn is_finished(&self) -> bool {
        *self.finished.lock().unwrap()
    }

    pub fn len(&self) -> usize {
        self.items.lock().unwrap().len()
    }

    pub fn is_asking(&self) -> bool {
        self.question.lock().unwrap().asked.is_some()
    }

    pub fn wait(&self, timeout: Duration) -> bool {
        let guard = self.finished.lock().unwrap();
        *self.done.wait_timeout_while(guard, timeout, |f| !*f).unwrap().0
    }

    /// Finished without a single failure or cancellation.
    pub fn succeeded(&self) -> bool {
        self.is_finished() && self.items.lock().unwrap().iter().all(|i| i.state == ItemState::Done)
    }

    pub fn outputs(&self) -> Vec<PathBuf> {
        self.items.lock().unwrap().iter().filter_map(|i| i.output.clone()).collect()
    }

    pub fn status(&self) -> Status {
        let finished = self.is_finished();
        let items = self.items.lock().unwrap().clone();
        let progress = self.progress.lock().unwrap().clone();
        let ended = |i: &&Item| !matches!(i.state, ItemState::Waiting | ItemState::Running);
        let done = items.iter().filter(ended).count() as f64;
        let running = if finished || done as usize == items.len() { 0.0 } else { progress.fraction() };
        Status {
            id: self.id,
            kind: self.kind,
            percent: (done + running) / items.len().max(1) as f64 * 100.0,
            current: progress.current(),
            items,
            finished,
            cancelled: self.is_cancelled(),
            asked: self.question.lock().unwrap().asked.clone(),
        }
    }
}

pub fn millis(t: SystemTime) -> Option<u64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

fn first_root(archive: &Archive) -> Option<PathBuf> {
    let first = archive.entries().iter().find_map(|e| safe::sanitize(&e.path))?;
    first.components().next().map(|c| PathBuf::from(c.as_os_str()))
}

/// "a.tar.gz" gives "a", "b.7z.001" gives "b", "c.part1.rar" gives "c".
pub fn folder_name(archive: &Path) -> PathBuf {
    let (mut stem, ext) = safe::split_name(archive);
    if ext.eq_ignore_ascii_case(".001") {
        stem = safe::split_name(Path::new(&stem)).0;
    }
    if ext.eq_ignore_ascii_case(".rar") {
        if let Some((base, n)) = stem.to_lowercase().rsplit_once(".part") {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                stem.truncate(base.len());
            }
        }
    }
    safe::sanitize(&stem).unwrap_or_else(|| "archive".into())
}

/// Later volumes of a set that is already selected would extract the same data again.
pub fn drop_extra_volumes(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let part = |p: &Path| {
        let name = p.file_name()?.to_string_lossy().to_lowercase();
        let (base, n) = name.strip_suffix(".rar")?.rsplit_once(".part")?;
        Some((p.with_file_name(base), n.parse::<u32>().ok()?))
    };
    let firsts: Vec<_> = files.iter().filter_map(|p| part(p)).filter(|(_, n)| *n == 1).map(|(b, _)| b).collect();
    files.into_iter().filter(|p| part(p).is_none_or(|(b, n)| n == 1 || !firsts.contains(&b))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn zip(dir: &Path, name: &str, files: &[&str], password: Option<&str>) -> PathBuf {
        let inputs: Vec<_> = files
            .iter()
            .map(|f| {
                let p = dir.join(f);
                fs::write(&p, format!("content of {f}")).unwrap();
                p
            })
            .collect();
        let options =
            CreateOptions { format: Format::Zip, level: Level::Fast, password: password.map(Into::into) };
        let made = engine().unwrap().create_archive(&dir.join(name), &inputs, &options, Arc::default()).unwrap();
        inputs.iter().for_each(|p| fs::remove_file(p).unwrap());
        made
    }

    fn extract(archive: &Path) -> Task {
        Task::Extract {
            archive: archive.into(),
            base: archive.parent().unwrap().into(),
            always_folder: false,
            opened: None,
        }
    }

    fn wait_question(job: &Job) -> Asked {
        for _ in 0..500 {
            if let Some(a) = job.status().asked {
                return a;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no question: {:?}", job.status().items);
    }

    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn smart_folder_rule() {
        let t = tempfile::tempdir().unwrap();
        let one = zip(t.path(), "one.zip", &["only.txt"], None);
        let many = zip(t.path(), "many.zip", &["a.txt", "b.txt"], None);
        let job = Job::start(vec![extract(&one), extract(&many), extract(&many)]);
        assert!(job.wait(LONG) && job.succeeded(), "{:?}", job.status().items);
        assert!(t.path().join("only.txt").exists() && !t.path().join("a.txt").exists());
        assert!(t.path().join("many/a.txt").exists() && t.path().join("many (2)/b.txt").exists());
        assert!(one.exists() && many.exists());
        assert_eq!(job.status().percent, 100.0);
    }

    #[test]
    fn asks_password_once_for_the_queue() {
        let t = tempfile::tempdir().unwrap();
        let a = zip(t.path(), "a.zip", &["1.txt"], Some("pw"));
        let b = zip(t.path(), "b.zip", &["2.txt"], Some("pw"));
        let job = Job::start(vec![extract(&a), extract(&b)]);
        let q = wait_question(&job);
        assert!(matches!(q.prompt, Prompt::Password { wrong: false, .. }));
        job.answer(q.id, Answer::Password { password: "no".into() });
        let again = loop {
            let n = wait_question(&job);
            if n.id != q.id {
                break n;
            }
        };
        assert!(matches!(again.prompt, Prompt::Password { wrong: true, .. }));
        job.answer(again.id, Answer::Password { password: "pw".into() });
        assert!(job.wait(LONG) && job.succeeded(), "{:?}", job.status().items);
        assert!(t.path().join("1.txt").exists() && t.path().join("2.txt").exists());
    }

    #[test]
    fn conflict_answer_applies_to_all() {
        let t = tempfile::tempdir().unwrap();
        let a = zip(t.path(), "a.zip", &["x.txt"], None);
        fs::write(t.path().join("x.txt"), "mine").unwrap();
        let job = Job::start(vec![extract(&a), extract(&a)]);
        let q = wait_question(&job);
        job.answer(q.id, Answer::Conflict { choice: Choice::Skip, all: true });
        assert!(job.wait(LONG) && job.succeeded());
        assert_eq!(fs::read_to_string(t.path().join("x.txt")).unwrap(), "mine");
    }

    #[test]
    fn cancel_while_asking_and_failures_continue() {
        let t = tempfile::tempdir().unwrap();
        let a = zip(t.path(), "a.zip", &["1.txt"], Some("pw"));
        let job = Job::start(vec![extract(&a), extract(&a)]);
        wait_question(&job);
        job.cancel();
        assert!(job.wait(LONG) && !job.succeeded());
        assert!(job.status().items.iter().all(|i| i.state == ItemState::Cancelled));

        let good = zip(t.path(), "g.zip", &["g.txt"], None);
        let bad = t.path().join("bad.zip");
        fs::write(&bad, "nope").unwrap();
        let job = Job::start(vec![extract(&bad), extract(&good)]);
        assert!(job.wait(LONG) && !job.succeeded());
        let items = job.status().items;
        assert_eq!(items[0].error.as_ref().unwrap().code, "unsupported");
        assert_eq!(items[1].state, ItemState::Done);
    }

    #[test]
    fn names_and_volumes() {
        let f = |s: &str| folder_name(Path::new(s)).to_string_lossy().into_owned();
        assert_eq!(f("a.tar.gz"), "a");
        assert_eq!(f("b.7z.001"), "b");
        assert_eq!(f("c.part01.rar"), "c");
        assert_eq!(f("v1.2.zip"), "v1.2");
        let v = ["d/c.part1.rar", "d/c.part2.rar", "d/z.part2.rar", "d/a.zip"].map(PathBuf::from).to_vec();
        assert_eq!(drop_extra_volumes(v).len(), 3);
    }
}
