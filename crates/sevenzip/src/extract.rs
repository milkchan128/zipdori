#![allow(non_snake_case)]
use crate::ffi::*;
use crate::streams::*;
use crate::{check, path, Engine, Error, Progress, Result};
use std::ffi::c_void;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use windows_core::{implement, Interface, BSTR, HRESULT};

/// Seconds between 1601 (FILETIME) and 1970 (Unix).
const EPOCH_DIFF: u64 = 11_644_473_600;

#[derive(Debug, Clone)]
pub struct Entry {
    pub index: u32,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub packed_size: Option<u64>,
    pub modified: Option<SystemTime>,
    pub encrypted: bool,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ItemError {
    Unsupported,
    Damaged,
    WrongPassword,
    /// The stored path tried to leave the destination folder.
    UnsafePath,
}

#[derive(Debug, Default)]
pub struct Report {
    pub files: usize,
    pub errors: Vec<(String, ItemError)>,
}

#[implement(IArchiveOpenCallback, ICryptoGetTextPassword)]
struct OpenCallback {
    password: Option<String>,
    asked: Arc<AtomicBool>,
}

impl IArchiveOpenCallback_Impl for OpenCallback_Impl {
    unsafe fn SetTotal(&self, _: *const u64, _: *const u64) -> HRESULT {
        S_OK
    }
    unsafe fn SetCompleted(&self, _: *const u64, _: *const u64) -> HRESULT {
        S_OK
    }
}

impl ICryptoGetTextPassword_Impl for OpenCallback_Impl {
    unsafe fn CryptoGetTextPassword(&self, out: *mut *const u16) -> HRESULT {
        self.asked.store(true, Ordering::Relaxed);
        give_password(&self.password, out)
    }
}

unsafe fn give_password(password: &Option<String>, out: *mut *const u16) -> HRESULT {
    match password {
        Some(p) => {
            *out = BSTR::from(p.as_str()).into_raw();
            S_OK
        }
        None => E_ABORT,
    }
}

pub struct Archive {
    raw: IInArchive,
    entries: Vec<Entry>,
    password: Option<String>,
}

impl Drop for Archive {
    fn drop(&mut self) {
        unsafe {
            let _ = self.raw.Close();
        }
    }
}

impl Engine {
    pub fn open(&self, file: &Path, password: Option<&str>) -> Result<Archive> {
        // Fail early with a real I/O error instead of "unsupported".
        File::open(file)?;
        let password = password.map(str::to_owned);
        for clsid in self.candidates(file) {
            let raw: IInArchive = self.create(&clsid)?;
            let error = IoSlot::default();
            let stream: IInStream = InFile { file: Mutex::new(File::open(file)?), error: error.clone() }.into();
            let asked = Arc::new(AtomicBool::new(false));
            let callback: IArchiveOpenCallback =
                OpenCallback { password: password.clone(), asked: asked.clone() }.into();
            let max_check = 1u64 << 20;
            let hr = unsafe { raw.Open(stream.as_raw(), &max_check, callback.as_raw()) };
            if hr == S_OK {
                let entries = read_entries(&raw, file)?;
                return Ok(Archive { raw, entries, password });
            }
            if let Some(e) = error.lock().unwrap().take() {
                return Err(e.into());
            }
            if asked.load(Ordering::Relaxed) {
                return Err(if password.is_some() { Error::WrongPassword } else { Error::PasswordRequired });
            }
        }
        Err(Error::Unsupported)
    }
}

fn read_entries(raw: &IInArchive, file: &Path) -> Result<Vec<Entry>> {
    let mut count = 0;
    check(unsafe { raw.GetNumberOfItems(&mut count) })?;
    let prop = |index, id| -> Result<PropVariant> {
        let mut v = PropVariant::default();
        check(unsafe { raw.GetProperty(index, id, &mut v) })?;
        Ok(v)
    };
    (0..count)
        .map(|index| {
            Ok(Entry {
                index,
                // Single-stream formats such as .gz may have no stored name.
                path: prop(index, kpidPath)?
                    .as_string()
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| file.file_stem().unwrap_or_default().to_string_lossy().into_owned()),
                is_dir: prop(index, kpidIsDir)?.as_bool(),
                size: prop(index, kpidSize)?.as_u64().unwrap_or(0),
                packed_size: prop(index, kpidPackSize)?.as_u64(),
                modified: prop(index, kpidMTime)?.as_filetime().and_then(|t| {
                    let unix = Duration::new(t / 10_000_000, (t % 10_000_000) as u32 * 100);
                    SystemTime::UNIX_EPOCH.checked_add(unix.checked_sub(Duration::from_secs(EPOCH_DIFF))?)
                }),
                encrypted: prop(index, kpidEncrypted)?.as_bool(),
            })
        })
        .collect()
}

impl Archive {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Extracts everything, or only `indices`. Existing files are never overwritten.
    /// Damaged items are listed in the report while the rest still gets extracted.
    pub fn extract(&self, dest: &Path, indices: Option<&[u32]>, progress: Arc<Progress>) -> Result<Report> {
        std::fs::create_dir_all(dest)?;
        // Canonical form is a verbatim path, which also lifts the 260-character limit.
        let dest = dest.canonicalize()?;
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            asked: AtomicBool::new(false),
            error: IoSlot::default(),
        });
        let callback: IArchiveExtractCallback = ExtractCallback {
            dest,
            entries: self.entries.clone(),
            password: self.password.clone(),
            progress,
            shared: shared.clone(),
        }
        .into();

        let sorted = indices.map(|list| {
            let mut v = list.to_vec();
            v.sort_unstable();
            v.dedup();
            v
        });
        let (ptr, count) = match &sorted {
            Some(v) if v.is_empty() => return Ok(Report::default()),
            Some(v) => (v.as_ptr(), v.len() as u32),
            None => (std::ptr::null(), u32::MAX),
        };
        let hr = unsafe { self.raw.Extract(ptr, count, 0, callback.as_raw()) };

        let mut state = shared.state.lock().unwrap();
        // Anything still open was interrupted, so remove the partial file.
        state.discard();
        if let Some(e) = shared.error.lock().unwrap().take() {
            return Err(e.into());
        }
        if hr == E_ABORT && self.password.is_none() && shared.asked.load(Ordering::Relaxed) {
            return Err(Error::PasswordRequired);
        }
        check(hr)?;
        Ok(std::mem::take(&mut state.report))
    }
}

struct Output {
    file: Arc<Mutex<File>>,
    path: PathBuf,
}

#[derive(Default)]
struct State {
    index: usize,
    output: Option<Output>,
    report: Report,
}

impl State {
    fn discard(&mut self) {
        if let Some(o) = self.output.take() {
            drop(o.file);
            let _ = std::fs::remove_file(o.path);
        }
    }
}

struct Shared {
    state: Mutex<State>,
    asked: AtomicBool,
    error: IoSlot,
}

#[implement(IArchiveExtractCallback, ICryptoGetTextPassword)]
struct ExtractCallback {
    dest: PathBuf,
    entries: Vec<Entry>,
    password: Option<String>,
    progress: Arc<Progress>,
    shared: Arc<Shared>,
}

impl ExtractCallback {
    fn open_output(&self, index: u32, state: &mut State) -> std::io::Result<Option<IOutStream>> {
        let entry = &self.entries[index as usize];
        let Some(relative) = path::sanitize(&entry.path) else {
            state.report.errors.push((entry.path.clone(), ItemError::UnsafePath));
            return Ok(None);
        };
        self.progress.set_current(&entry.path);
        let target = self.dest.join(relative);
        if entry.is_dir {
            std::fs::create_dir_all(target)?;
            return Ok(None);
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let (file, path) = path::create_unique(&target)?;
        let file = Arc::new(Mutex::new(file));
        state.output = Some(Output { file: file.clone(), path });
        let stream: IOutStream = OutFile { file, error: self.shared.error.clone() }.into();
        Ok(Some(stream))
    }
}

impl IProgress_Impl for ExtractCallback_Impl {
    unsafe fn SetTotal(&self, total: u64) -> HRESULT {
        self.progress.on_total(total)
    }
    unsafe fn SetCompleted(&self, completed: *const u64) -> HRESULT {
        self.progress.on_completed(completed)
    }
}

impl IArchiveExtractCallback_Impl for ExtractCallback_Impl {
    unsafe fn GetStream(&self, index: u32, stream: *mut *mut c_void, ask_mode: i32) -> HRESULT {
        *stream = std::ptr::null_mut();
        if self.progress.is_cancelled() {
            return E_ABORT;
        }
        let mut state = self.shared.state.lock().unwrap();
        state.index = index as usize;
        // 0 = extract. Other modes only test or skip data in solid blocks.
        if ask_mode != 0 {
            return S_OK;
        }
        match self.open_output(index, &mut state) {
            Ok(Some(s)) => {
                *stream = s.into_raw();
                S_OK
            }
            Ok(None) => S_OK,
            Err(e) => {
                self.shared.error.lock().unwrap().get_or_insert(e);
                E_FAIL
            }
        }
    }

    unsafe fn PrepareOperation(&self, _: i32) -> HRESULT {
        S_OK
    }

    unsafe fn SetOperationResult(&self, result: i32) -> HRESULT {
        let mut state = self.shared.state.lock().unwrap();
        let entry = &self.entries[state.index];
        if result == 0 {
            if let Some(o) = state.output.take() {
                if let Some(t) = entry.modified {
                    let _ = o.file.lock().unwrap().set_modified(t);
                }
                state.report.files += 1;
            }
            return S_OK;
        }
        state.discard();
        let kind = match result {
            1 => ItemError::Unsupported,
            9 => ItemError::WrongPassword,
            // Older encryption cannot tell a wrong password from damaged data.
            2 | 3 if entry.encrypted => ItemError::WrongPassword,
            _ => ItemError::Damaged,
        };
        state.report.errors.push((entry.path.clone(), kind));
        S_OK
    }
}

impl ICryptoGetTextPassword_Impl for ExtractCallback_Impl {
    unsafe fn CryptoGetTextPassword(&self, out: *mut *const u16) -> HRESULT {
        self.shared.asked.store(true, Ordering::Relaxed);
        give_password(&self.password, out)
    }
}
