use crate::browse::{Browser, Row, Tree};
use crate::error::Failure;
use crate::job::{self, engine, Answer, Job, Status, Task};
use crate::settings::{Settings, Store};
use crate::sys::{self, TempRoot};
use serde::{Deserialize, Serialize};
use sevenzip::{path as safe, CreateOptions, Format, Level, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use zipdori_common::{archive_stem, is_archive, is_korean, ARCHIVE_EXTENSIONS};

type Reply<T> = Result<T, Failure>;

#[derive(Serialize, Clone)]
#[serde(tag = "view", rename_all = "camelCase")]
pub enum View {
    Home,
    Browse { path: PathBuf },
    Compress { inputs: Vec<PathBuf> },
    /// Small window that closes itself when the job succeeds.
    Job,
}

pub struct AppState {
    pub view: View,
    pub job: Mutex<Option<Arc<Job>>>,
    pub browser: Mutex<Option<Browser>>,
    pub temp: TempRoot,
}

impl AppState {
    pub fn current_job(&self) -> Option<Arc<Job>> {
        self.job.lock().unwrap().clone()
    }

    /// One job at a time per window.
    fn start(&self, tasks: Vec<Task>) -> Reply<Arc<Job>> {
        let mut slot = self.job.lock().unwrap();
        if slot.as_ref().is_some_and(|j| !j.is_finished()) {
            return Err(Failure::new("busy"));
        }
        let job = Job::start(tasks);
        *slot = Some(job.clone());
        Ok(job)
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Reply<T> + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|_| Err(Failure::new("failed")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    #[serde(flatten)]
    view: View,
    settings: Settings,
    is_store: bool,
    is_korean: bool,
    version: &'static str,
}

#[tauri::command]
pub fn startup(state: State<AppState>, store: State<Store>) -> Startup {
    Startup {
        view: state.view.clone(),
        settings: store.get(),
        is_store: cfg!(feature = "store"),
        is_korean: is_korean(),
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// The first frame is on screen.
#[tauri::command]
pub fn painted(_app: AppHandle) {
    #[cfg(feature = "bench")]
    crate::bench::finish(&_app);
}

#[tauri::command]
pub fn job_status(state: State<AppState>) -> Option<Status> {
    state.current_job().map(|j| j.status())
}

#[tauri::command]
pub fn job_cancel(state: State<AppState>) {
    if let Some(j) = state.current_job() {
        j.cancel();
    }
}

#[tauri::command]
pub fn job_answer(state: State<AppState>, id: u32, answer: Answer) {
    if let Some(j) = state.current_job() {
        j.answer(id, answer);
    }
}

/// Follow-up the user asked for in settings.
pub fn after_success(job: &Job, settings: &Settings) {
    if settings.open_folder_after {
        if let Some(p) = job.outputs().last() {
            sys::reveal(p);
        }
    }
}

#[tauri::command]
pub fn job_reveal(state: State<AppState>) {
    if let Some(p) = state.current_job().and_then(|j| j.outputs().pop()) {
        sys::reveal(&p);
    }
}

#[tauri::command]
pub fn job_done(state: State<AppState>, store: State<Store>) {
    if let Some(j) = state.current_job().filter(|j| j.succeeded()) {
        after_success(&j, &store.get());
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    path: PathBuf,
    name: String,
    files: usize,
    size: u64,
    legacy_names: bool,
    code_page: Option<u32>,
}

#[tauri::command]
pub async fn open_archive(
    app: AppHandle,
    path: PathBuf,
    password: Option<String>,
    code_page: Option<u32>,
) -> Reply<Opened> {
    blocking(move || {
        let options = OpenOptions { password, code_page, ..Default::default() };
        let archive = engine()?.open(&path, &options)?;
        let tree = Tree::new(archive.entries());
        let opened = Opened {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            files: tree.file_count(),
            size: tree.total_size(),
            legacy_names: archive.has_legacy_names(),
            code_page: archive.code_page(),
            path: path.clone(),
        };
        app.state::<Store>().add_recent(&path);
        let zone = sys::read_zone(&path);
        let browser = Browser { file: path, archive: Arc::new(Mutex::new(archive)), tree, zone };
        *app.state::<AppState>().browser.lock().unwrap() = Some(browser);
        Ok(opened)
    })
    .await
}

#[tauri::command]
pub fn close_archive(state: State<AppState>) {
    *state.browser.lock().unwrap() = None;
}

#[tauri::command(async)]
pub fn list_dir(state: State<AppState>, dir: String) -> Vec<Row> {
    state.browser.lock().unwrap().as_ref().map(|b| b.tree.list(&dir)).unwrap_or_default()
}

#[tauri::command(async)]
pub fn search(state: State<AppState>, text: String) -> Vec<Row> {
    state.browser.lock().unwrap().as_ref().map(|b| b.tree.search(&text)).unwrap_or_default()
}

fn depth(dir: &str) -> usize {
    dir.split('/').filter(|p| !p.is_empty()).count()
}

/// Selected items share a parent, except search results, which are placed one by one.
fn item_tasks(b: &Browser, paths: &[String], dest: &Path) -> Vec<Task> {
    let mut groups: Vec<(usize, Vec<String>)> = Vec::new();
    for p in paths {
        let strip = depth(p).saturating_sub(1);
        match groups.iter_mut().find(|(s, _)| *s == strip) {
            Some((_, g)) => g.push(p.clone()),
            None => groups.push((strip, vec![p.clone()])),
        }
    }
    let name = b.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    groups
        .into_iter()
        .map(|(strip, g)| Task::ExtractItems {
            name: name.clone(),
            opened: b.archive.clone(),
            zone: b.zone.clone(),
            indices: b.tree.indices(&g),
            strip,
            dest: dest.to_path_buf(),
        })
        .collect()
}

/// Extracts the open archive, or only `paths`. Without `dest` the archive's own folder is used.
#[tauri::command]
pub fn extract_open(state: State<AppState>, paths: Option<Vec<String>>, dest: Option<PathBuf>) -> Reply<()> {
    let tasks = {
        let guard = state.browser.lock().unwrap();
        let b = guard.as_ref().ok_or(Failure::new("notFound"))?;
        let base = dest.or_else(|| b.file.parent().map(Path::to_path_buf)).ok_or(Failure::new("notFound"))?;
        match paths {
            Some(p) => item_tasks(b, &p, &base),
            None => vec![Task::Extract {
                archive: b.file.clone(),
                base,
                always_folder: false,
                opened: Some(b.archive.clone()),
            }],
        }
    };
    state.start(tasks).map(|_| ())
}

#[tauri::command]
pub fn extract_files(state: State<AppState>, files: Vec<PathBuf>, dest: Option<PathBuf>) -> Reply<()> {
    state.start(extract_tasks(files, dest.as_deref(), false)).map(|_| ())
}

pub fn extract_tasks(files: Vec<PathBuf>, dest: Option<&Path>, always_folder: bool) -> Vec<Task> {
    job::drop_extra_volumes(files)
        .into_iter()
        .map(|archive| Task::Extract {
            base: dest.or(archive.parent()).unwrap_or(Path::new(".")).to_path_buf(),
            archive,
            always_folder,
            opened: None,
        })
        .collect()
}

/// Gives a password to the open archive after checking it.
#[tauri::command]
pub async fn unlock(app: AppHandle, password: String) -> Reply<()> {
    blocking(move || {
        let archive = app.state::<AppState>().browser.lock().unwrap().as_ref().map(|b| b.archive.clone());
        let archive = archive.ok_or(Failure::new("notFound"))?;
        let mut a = archive.lock().unwrap();
        a.set_password(Some(password));
        match a.check_password(Arc::default()) {
            Ok(true) => Ok(()),
            other => {
                a.set_password(None);
                Err(other.err().map_or(Failure::new("wrongPassword"), Into::into))
            }
        }
    })
    .await
}

/// Opens one file with its usual program, from a temporary copy.
#[tauri::command]
pub async fn open_inner(app: AppHandle, path: String, confirmed: bool) -> Reply<()> {
    if !confirmed && sys::is_executable(Path::new(&path)) {
        return Err(Failure::new("confirmExecutable"));
    }
    blocking(move || {
        let state = app.state::<AppState>();
        let dir = state.temp.fresh_dir()?;
        let job = {
            let guard = state.browser.lock().unwrap();
            let b = guard.as_ref().ok_or(Failure::new("notFound"))?;
            if b.archive.lock().unwrap().needs_password() {
                return Err(Failure::new("passwordRequired"));
            }
            state.start(item_tasks(b, std::slice::from_ref(&path), &dir))?
        };
        while !job.wait(Duration::from_secs(1)) {}
        if !job.succeeded() {
            // The progress view already shows why.
            return Ok(());
        }
        let file = std::fs::read_dir(&dir)?.next().ok_or(Failure::new("notFound"))??.path();
        // Programs then offer "Save as" instead of silently editing a temporary copy.
        let mut p = std::fs::metadata(&file)?.permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&file, p)?;
        if sys::open_path(&file) { Ok(()) } else { Err(Failure::new("noProgram")) }
    })
    .await
}

/// Resolves when the drag ends.
#[tauri::command]
pub async fn drag_out(app: AppHandle, paths: Vec<String>) -> Reply<bool> {
    let state = app.state::<AppState>();
    let dir = state.temp.fresh_dir()?;
    let (tasks, targets) = {
        let guard = state.browser.lock().unwrap();
        let b = guard.as_ref().ok_or(Failure::new("notFound"))?;
        // `try_lock` fails only while a job is using the archive.
        let needs = b.archive.try_lock().map_err(|_| Failure::new("busy"))?.needs_password();
        if needs {
            return Err(Failure::new("passwordRequired"));
        }
        let names = paths.iter().filter_map(|p| safe::sanitize(p.rsplit('/').next()?));
        (item_tasks(b, &paths, &dir), names.map(|n| dir.join(n)).collect::<Vec<_>>())
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let extract = Box::new(move || {
            let state = handle.state::<AppState>();
            // A finished, empty job makes the drag end as cancelled.
            state.start(tasks).unwrap_or_else(|_| Job::start(Vec::new()))
        });
        let _ = tx.send(crate::drag::start(&targets, extract).unwrap_or(false));
    })
    .map_err(|_| Failure::new("failed"))?;
    blocking(move || rx.recv().map_err(|_| Failure::new("failed"))).await
}

#[derive(Serialize)]
pub struct CompressDefaults {
    name: String,
    dir: PathBuf,
}

#[tauri::command]
pub fn compress_defaults(inputs: Vec<PathBuf>) -> CompressDefaults {
    CompressDefaults {
        name: archive_stem(&inputs),
        dir: inputs.first().and_then(|p| p.parent()).unwrap_or(Path::new("")).to_path_buf(),
    }
}

#[derive(Deserialize)]
pub struct CompressRequest {
    inputs: Vec<PathBuf>,
    dir: PathBuf,
    name: String,
    format: String,
    level: String,
    password: Option<String>,
}

#[tauri::command]
pub fn compress(state: State<AppState>, request: CompressRequest) -> Reply<()> {
    let (format, ext) = match request.format.as_str() {
        "7z" => (Format::SevenZip, "7z"),
        "tar.gz" => (Format::TarGz, "tar.gz"),
        _ => (Format::Zip, "zip"),
    };
    let level = match request.level.as_str() {
        "fast" => Level::Fast,
        "small" => Level::Small,
        _ => Level::Normal,
    };
    let name = request.name.trim();
    // Reject names Windows would change, so the file gets exactly the name that was typed.
    if name.is_empty() || name.contains(['/', '\\']) || safe::sanitize(name) != Some(PathBuf::from(name)) {
        return Err(Failure::new("badName"));
    }
    if !request.dir.is_dir() {
        return Err(Failure::new("notFound"));
    }
    let password = request.password.filter(|p| !p.is_empty() && format != Format::TarGz);
    let target = request.dir.join(format!("{name}.{ext}"));
    let options = CreateOptions { format, level, password };
    state.start(vec![Task::Compress { inputs: request.inputs, target, options }]).map(|_| ())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Dropped {
    Archive,
    Archives,
    Files,
}

#[tauri::command]
pub fn classify(paths: Vec<PathBuf>) -> Dropped {
    if !paths.iter().all(|p| is_archive(p) && p.is_file()) {
        Dropped::Files
    } else if paths.len() == 1 {
        Dropped::Archive
    } else {
        Dropped::Archives
    }
}

fn dialog(window: &WebviewWindow) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_parent(window)
}

#[tauri::command]
pub async fn pick_folder(window: WebviewWindow, start: Option<PathBuf>) -> Option<PathBuf> {
    let mut d = dialog(&window);
    if let Some(s) = start {
        d = d.set_directory(s);
    }
    d.pick_folder().await.map(|f| f.path().to_path_buf())
}

#[tauri::command]
pub async fn pick_files(window: WebviewWindow, archives: bool) -> Vec<PathBuf> {
    let mut d = dialog(&window);
    if archives {
        d = d.add_filter("ZIP, 7Z, RAR, TAR, ISO...", &ARCHIVE_EXTENSIONS);
    }
    let files = d.pick_files().await.unwrap_or_default();
    files.iter().map(|f| f.path().to_path_buf()).collect()
}

#[tauri::command]
pub async fn pick_folders(window: WebviewWindow) -> Vec<PathBuf> {
    let files = dialog(&window).pick_folders().await.unwrap_or_default();
    files.iter().map(|f| f.path().to_path_buf()).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct SettingsPatch {
    extract_on_open: Option<bool>,
    open_folder_after: Option<bool>,
    keep_recent: Option<bool>,
    auto_update: Option<bool>,
    language: Option<String>,
    asked_default_app: Option<bool>,
    clear_recent: bool,
}

#[tauri::command]
pub fn update_settings(store: State<Store>, patch: SettingsPatch) -> Settings {
    store.update(|s| {
        s.extract_on_open = patch.extract_on_open.unwrap_or(s.extract_on_open);
        s.open_folder_after = patch.open_folder_after.unwrap_or(s.open_folder_after);
        s.keep_recent = patch.keep_recent.unwrap_or(s.keep_recent);
        s.auto_update = patch.auto_update.unwrap_or(s.auto_update);
        s.asked_default_app = patch.asked_default_app.unwrap_or(s.asked_default_app);
        if let Some(l) = patch.language {
            s.language = l;
        }
        if patch.clear_recent {
            s.recent.clear();
        }
    })
}

#[tauri::command]
pub fn open_link(kind: String) {
    let url = match kind.as_str() {
        "support" => "https://support.mlkc.kr",
        "issues" => "https://github.com/milkchan128/zipdori/issues",
        "source" => "https://github.com/milkchan128/zipdori",
        "defaultApps" if cfg!(feature = "store") => "ms-settings:defaultapps",
        "defaultApps" => "ms-settings:defaultapps?registeredAppUser=Zipdori",
        _ => return,
    };
    sys::shell_open(url);
}

#[tauri::command]
pub fn install_update(_app: AppHandle) -> Reply<()> {
    #[cfg(not(feature = "store"))]
    return crate::update::install(&_app).map_err(Failure::new);
    #[cfg(feature = "store")]
    Err(Failure::new("updateFailed"))
}
