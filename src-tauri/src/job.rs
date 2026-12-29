use serde::Serialize;
use sevenzip::{Engine, Progress};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Outcome = Result<(), String>;

#[derive(Default)]
pub struct Job {
    active: bool,
    progress: Arc<Progress>,
    outcome: Arc<OnceLock<Outcome>>,
}

#[derive(Serialize)]
pub struct Status {
    active: bool,
    percent: f64,
    current: String,
    finished: bool,
    error: Option<String>,
}

impl Job {
    pub fn extract(archive: PathBuf) -> Self {
        let job = Self { active: true, ..Default::default() };
        let (progress, outcome) = (job.progress.clone(), job.outcome.clone());
        std::thread::spawn(move || {
            let _ = outcome.set(run(&archive, progress));
            #[cfg(feature = "bench")]
            crate::bench::mark("job done");
        });
        job
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn cancel(&self) {
        self.progress.cancel();
    }

    pub fn status(&self) -> Status {
        let outcome = self.outcome.get();
        let total = self.progress.total();
        Status {
            active: self.active,
            percent: match outcome {
                Some(Ok(())) => 100.0,
                _ if total == 0 => 0.0,
                _ => (self.progress.done() as f64 / total as f64 * 100.0).min(100.0),
            },
            current: self.progress.current(),
            finished: outcome.is_some(),
            error: outcome.and_then(|o| o.clone().err()),
        }
    }
}

fn run(archive: &Path, progress: Arc<Progress>) -> Outcome {
    let dll = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("7z.dll");
    let engine = Engine::load(&dll).map_err(|e| e.to_string())?;
    let opened = engine.open(archive, None).map_err(|e| e.to_string())?;
    #[cfg(feature = "bench")]
    crate::bench::mark("extracting");
    let report = opened.extract(&archive.with_extension(""), None, progress).map_err(|e| e.to_string())?;
    match report.errors.len() {
        0 => Ok(()),
        n => Err(format!("{n}개 파일을 풀지 못했습니다.")),
    }
}
