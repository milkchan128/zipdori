#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "bench")]
mod bench;
mod job;

use job::Job;
use std::path::PathBuf;
use tauri::webview::Color;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
fn job_status(job: State<Job>) -> job::Status {
    job.status()
}

#[tauri::command]
fn cancel_job(job: State<Job>) {
    job.cancel();
}

/// The first frame is on screen.
#[tauri::command]
fn painted(_app: tauri::AppHandle) {
    #[cfg(feature = "bench")]
    bench::finish(&_app);
}

fn main() {
    #[cfg(feature = "bench")]
    bench::mark("main");

    let mut args = std::env::args_os().skip(1);
    let archive = match args.next() {
        Some(a) if a == "extract" => args.next().map(PathBuf::from),
        _ => None,
    };
    // Work starts here, before any window exists.
    let job = archive.map(Job::extract).unwrap_or_default();
    let (width, height) = if job.is_active() { (420.0, 170.0) } else { (760.0, 520.0) };

    tauri::Builder::default()
        .manage(job)
        .invoke_handler(tauri::generate_handler![job_status, cancel_job, painted])
        .setup(move |app| {
            #[cfg(feature = "bench")]
            bench::mark("setup");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("집도리")
                .inner_size(width, height)
                .center()
                // Matches --bg, so there is no white flash before the page loads.
                .background_color(Color(0xFB, 0xF6, 0xEC, 0xFF))
                .build()?;
            #[cfg(feature = "bench")]
            bench::mark("window");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start");
}
