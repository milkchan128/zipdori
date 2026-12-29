#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "bench")]
mod bench;
mod browse;
mod cli;
mod commands;
mod drag;
mod error;
mod job;
mod register;
mod settings;
mod sys;
#[cfg(not(feature = "store"))]
mod update;

use cli::Launch;
use commands::{AppState, View};
use job::{Job, Task};
use settings::Store;
use sevenzip::{CreateOptions, Format, Level};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::webview::Color;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use zipdori_common::{archive_stem, is_korean};

/// Jobs that end within this time never show a window. WebView2 needs about half a second more.
const QUIET: Duration = Duration::from_millis(500);

fn main() {
    #[cfg(feature = "bench")]
    bench::mark("main");

    let store = Store::load();
    let extract = |files, dest: Option<PathBuf>, folder| {
        Some(Job::start(commands::extract_tasks(files, dest.as_deref(), folder)))
    };
    let (view, job) = match cli::parse(std::env::args_os().skip(1)) {
        Launch::Register => {
            let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
            let ok = dir.is_some_and(|d| register::register(&d).is_ok());
            std::process::exit(!ok as i32);
        }
        Launch::Unregister => std::process::exit(register::unregister().is_err() as i32),
        Launch::Home => (View::Home, None),
        Launch::Open(path) if store.get().extract_on_open => (View::Job, extract(vec![path], None, false)),
        Launch::Open(path) => (View::Browse { path }, None),
        Launch::ExtractHere(files) => (View::Job, extract(files, None, false)),
        Launch::ExtractFolder(files) => (View::Job, extract(files, None, true)),
        Launch::ExtractTo(files) => {
            let start = files[0].parent().unwrap_or(&files[0]).to_path_buf();
            let Some(dest) = rfd::FileDialog::new().set_directory(start).pick_folder() else { return };
            (View::Job, extract(files, Some(dest), false))
        }
        Launch::Compress(inputs) => (View::Job, Some(Job::start(vec![quick_zip(inputs)]))),
        Launch::CompressOptions(inputs) => (View::Compress { inputs }, None),
    };

    if let Some(job) = &job {
        if finishes_quietly(job) {
            commands::after_success(job, &store.get());
            return;
        }
    }
    if let Err(e) = run(view, job, store) {
        sys::error_box(&if is_korean() {
            format!("집도리 창을 열지 못했습니다. Microsoft Edge WebView2 런타임이 설치되어 있는지 확인해 주세요.\n\n{e}")
        } else {
            format!("Zipdori could not open its window. Check that Microsoft Edge WebView2 Runtime is installed.\n\n{e}")
        });
    }
}

fn quick_zip(inputs: Vec<PathBuf>) -> Task {
    let dir = inputs[0].parent().unwrap_or(&inputs[0]).to_path_buf();
    Task::Compress {
        target: dir.join(format!("{}.zip", archive_stem(&inputs))),
        inputs,
        options: CreateOptions { format: Format::Zip, level: Level::Normal, password: None },
    }
}

fn finishes_quietly(job: &Job) -> bool {
    if cfg!(feature = "bench") {
        return false;
    }
    let step = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    while waited < QUIET && !job.is_asking() {
        if job.wait(step) {
            return job.succeeded();
        }
        waited += step;
    }
    false
}

fn run(view: View, job: Option<Arc<Job>>, store: Store) -> tauri::Result<()> {
    let (width, height, resizable) = match view {
        // Room for a password or conflict question, plus a short queue.
        View::Job => (460.0, if job.as_ref().is_some_and(|j| j.len() > 1) { 400.0 } else { 280.0 }, false),
        View::Compress { .. } => (480.0, 540.0, false),
        _ => (820.0, 580.0, true),
    };
    #[cfg(not(feature = "store"))]
    let is_main = matches!(view, View::Home | View::Browse { .. });
    let state = AppState { view, job: Mutex::new(job), browser: Mutex::default(), temp: sys::TempRoot::new() };

    let builder = tauri::Builder::default().manage(state).manage(store);
    #[cfg(not(feature = "store"))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build()).manage(update::Ready::default());

    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::startup,
            commands::painted,
            commands::job_status,
            commands::job_cancel,
            commands::job_answer,
            commands::job_reveal,
            commands::job_done,
            commands::open_archive,
            commands::close_archive,
            commands::list_dir,
            commands::search,
            commands::extract_open,
            commands::extract_files,
            commands::unlock,
            commands::open_inner,
            commands::drag_out,
            commands::compress_defaults,
            commands::compress,
            commands::classify,
            commands::pick_folder,
            commands::pick_files,
            commands::pick_folders,
            commands::update_settings,
            commands::open_link,
            commands::install_update,
        ])
        .setup(move |app| {
            #[cfg(feature = "bench")]
            bench::mark("setup");
            // Matches --bg, so nothing flashes before the page loads.
            let background = if sys::uses_dark_theme() { Color(0x1E, 0x19, 0x15, 255) } else { Color(0xFB, 0xF6, 0xEC, 255) };
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(if is_korean() { "집도리" } else { "Zipdori" })
                .inner_size(width, height)
                .min_inner_size(if resizable { 560.0 } else { width }, if resizable { 420.0 } else { 180.0 })
                .resizable(resizable)
                .maximizable(resizable)
                .decorations(false)
                .center()
                .background_color(background);
            // Lets scripts/e2e.mjs drive the window. Never part of a release build.
            #[cfg(debug_assertions)]
            let window = match std::env::var("ZIPDORI_DEBUG_PORT") {
                Ok(port) => window.additional_browser_args(&format!("--remote-debugging-port={port}")),
                Err(_) => window,
            };
            window.build()?;
            #[cfg(feature = "bench")]
            bench::mark("window");
            #[cfg(not(feature = "store"))]
            if is_main && !cfg!(debug_assertions) {
                update::check_in_background(app.handle());
            }
            std::thread::spawn(sys::TempRoot::clean_old);
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else { return };
            let Some(job) = window.state::<AppState>().current_job().filter(|j| !j.is_finished()) else { return };
            // Leaving now would strand half-written files, so stop the job first.
            api.prevent_close();
            job.cancel();
            let _ = window.hide();
            let app = window.app_handle().clone();
            std::thread::spawn(move || {
                job.wait(Duration::from_secs(30));
                app.exit(0);
            });
        })
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            let state = app.state::<AppState>();
            // Close the archive before deleting files it may still read.
            *state.browser.lock().unwrap() = None;
            state.temp.clean();
        }
    });
    Ok(())
}
