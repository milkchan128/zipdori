//! Quiet updates for the installer build: check once a day, download, install only when asked.
use crate::settings::Store;
use crate::sys::JobMarker;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const DAY: u64 = 24 * 3600;

#[derive(Default)]
pub struct Ready(Mutex<Option<(Update, Vec<u8>)>>);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn check_in_background(app: &AppHandle) {
    let settings = app.state::<Store>().get();
    if !settings.auto_update || now().saturating_sub(settings.last_update_check) < DAY {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Being offline is normal, so failures stay silent and the next start tries again.
        let _ = download(&app).await;
    });
}

async fn download(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let found = app.updater()?.check().await?;
    app.state::<Store>().update(|s| s.last_update_check = now());
    if let Some(update) = found {
        // The plugin verifies the signature here.
        let bytes = update.download(|_, _| {}, || {}).await?;
        let version = update.version.clone();
        *app.state::<Ready>().0.lock().unwrap() = Some((update, bytes));
        let _ = app.emit("update-ready", version);
    }
    Ok(())
}

/// Returns an error code while any Zipdori window is still working.
pub fn install(app: &AppHandle) -> Result<(), &'static str> {
    if JobMarker::exists() {
        return Err("updateBusy");
    }
    let ready = app.state::<Ready>();
    let guard = ready.0.lock().unwrap();
    let (update, bytes) = guard.as_ref().ok_or("updateFailed")?;
    update.install(bytes).map_err(|_| "updateFailed")
}
