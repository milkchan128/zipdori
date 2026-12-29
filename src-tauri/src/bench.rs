//! Startup timing, measured from process creation. Output goes to the file in ZIPDORI_BENCH.
use std::sync::Mutex;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

static MARKS: Mutex<Vec<(&str, f64)>> = Mutex::new(Vec::new());

fn since_start_ms() -> f64 {
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    let (mut created, mut a, mut b, mut c) = Default::default();
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut created, &mut a, &mut b, &mut c).unwrap();
        (ticks(GetSystemTimePreciseAsFileTime()) as f64 - ticks(created) as f64) / 10_000.0
    }
}

pub fn mark(name: &'static str) {
    MARKS.lock().unwrap().push((name, since_start_ms()));
}

pub fn finish(app: &tauri::AppHandle) {
    mark("painted");
    let app = app.clone();
    std::thread::spawn(move || {
        // Leaves time to sample memory from outside.
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let line: Vec<String> = MARKS.lock().unwrap().iter().map(|(n, t)| format!("\"{n}\":{t:.0}")).collect();
        if let Some(path) = std::env::var_os("ZIPDORI_BENCH") {
            let _ = std::fs::write(path, format!("{{{}}}", line.join(",")));
        }
        app.exit(0);
    });
}
