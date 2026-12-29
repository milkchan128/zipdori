//! Small Windows helpers.
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::System::Threading::CreateMutexW;
#[cfg(not(feature = "store"))]
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, SW_SHOWNORMAL};
use windows_core::{w, HSTRING, PCWSTR};

const JOB_MARKER: PCWSTR = w!("Local\\zipdori-job");

/// A named object that exists while this process extracts or compresses.
pub struct JobMarker(Option<HANDLE>);

impl JobMarker {
    pub fn new() -> Self {
        Self(unsafe { CreateMutexW(None, false, JOB_MARKER).ok() })
    }
    /// True when any Zipdori process is working.
    #[cfg(not(feature = "store"))]
    pub fn exists() -> bool {
        unsafe {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, JOB_MARKER) {
                Ok(h) => {
                    let _ = CloseHandle(h);
                    true
                }
                Err(_) => false,
            }
        }
    }
}

impl Drop for JobMarker {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}

/// The "downloaded from the internet" mark of a file.
pub fn read_zone(file: &Path) -> Option<Vec<u8>> {
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::read(stream).ok().filter(|z| z.len() <= 4096)
}

pub fn shell_open(target: &str) -> bool {
    let target = HSTRING::from(target);
    unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL).0 as usize > 32 }
}

pub fn open_path(path: &Path) -> bool {
    shell_open(&path.to_string_lossy())
}

/// Shows items selected in Explorer. All of them must share a folder.
pub fn reveal(path: &Path) {
    let Some(parent) = path.parent() else { return };
    let plain = |p: &Path| HSTRING::from(p.to_string_lossy().trim_start_matches(r"\\?\"));
    unsafe {
        let folder = ILCreateFromPathW(&plain(parent));
        let item = ILCreateFromPathW(&plain(path));
        if !folder.is_null() && !item.is_null() {
            let _ = SHOpenFolderAndSelectItems(folder, Some(&[item as *const _]), 0);
        }
        ILFree(Some(folder));
        ILFree(Some(item));
    }
}

pub fn error_box(text: &str) {
    unsafe {
        MessageBoxW(None::<HWND>, &HSTRING::from(text), w!("Zipdori"), MB_ICONERROR);
    }
}

pub fn uses_dark_theme() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_u32("AppsUseLightTheme"))
        .is_ok_and(|v| v == 0)
}

/// Files whose default action runs code.
pub fn is_executable(path: &Path) -> bool {
    const RISKY: [&str; 28] = [
        "exe", "com", "bat", "cmd", "scr", "pif", "msi", "msp", "msix", "appx", "ps1", "vbs", "vbe", "js", "jse",
        "wsf", "wsh", "hta", "cpl", "lnk", "reg", "jar", "url", "inf", "scf", "msc", "application", "chm",
    ];
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    RISKY.contains(&ext.as_str())
}

/// Per-process folder for files opened or dragged out of an archive.
pub struct TempRoot(PathBuf);

impl TempRoot {
    pub fn new() -> Self {
        Self(std::env::temp_dir().join("zipdori-open").join(std::process::id().to_string()))
    }

    pub fn fresh_dir(&self) -> std::io::Result<PathBuf> {
        sevenzip::path::create_unique_dir(&self.0.join("files"))
    }

    pub fn clean(&self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }

    /// Removes folders left by crashed runs or files that were still in use.
    pub fn clean_old() {
        const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
        for dir in std::fs::read_dir(std::env::temp_dir().join("zipdori-open")).into_iter().flatten().flatten() {
            let age = dir.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if age.is_some_and(|a| a > DAY) {
                let _ = std::fs::remove_dir_all(dir.path());
            }
        }
    }
}
