#![allow(non_snake_case, non_upper_case_globals)]
use crate::encoding;
use crate::ffi::*;
use crate::streams::*;
use crate::{check, path, Engine, Error, Handler, Progress, Result};
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{File, OpenOptions as FileOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tempfile::TempPath;
use windows_core::{implement, Interface, BSTR, HRESULT, PCWSTR};

/// Seconds between 1601 (FILETIME) and 1970 (Unix).
const EPOCH_DIFF: u64 = 11_644_473_600;

/// Formats that hold a single stream, which is often a TAR.
const COMPRESSORS: [&str; 7] = ["gzip", "bzip2", "xz", "zstd", "lzma", "lzma86", "z"];
const TAR_SHORTCUTS: [&str; 7] = ["tgz", "tbz", "tbz2", "txz", "tzst", "tlz", "taz"];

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
    pub skipped: usize,
    pub errors: Vec<(String, ItemError)>,
}

#[derive(Debug, Clone)]
pub struct Conflict {
    pub path: PathBuf,
    pub old_size: u64,
    pub old_modified: Option<SystemTime>,
    pub new_size: u64,
    pub new_modified: Option<SystemTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Overwrite,
    Skip,
    KeepBoth,
    Cancel,
}

type OnConflict = Arc<dyn Fn(&Conflict) -> Decision + Send + Sync>;

#[derive(Clone, Default)]
pub struct ExtractOptions {
    /// `None` extracts everything.
    pub indices: Option<Vec<u32>>,
    /// Number of leading folders to drop from every path.
    pub strip: usize,
    /// Zone.Identifier contents to copy onto every extracted file.
    pub zone: Option<Vec<u8>>,
    /// Without a handler both files are kept.
    pub on_conflict: Option<OnConflict>,
}

#[derive(Clone, Default)]
pub struct OpenOptions {
    pub password: Option<String>,
    /// Forces the code page of unflagged ZIP names instead of detecting it.
    pub code_page: Option<u32>,
    pub progress: Arc<Progress>,
}

#[implement(IArchiveOpenCallback, IArchiveOpenVolumeCallback, ICryptoGetTextPassword)]
struct OpenCallback {
    /// Set only for real files, where sibling volumes can exist.
    file: Option<PathBuf>,
    password: Option<String>,
    asked: Arc<AtomicBool>,
    progress: Arc<Progress>,
    error: IoSlot,
}

impl IArchiveOpenCallback_Impl for OpenCallback_Impl {
    unsafe fn SetTotal(&self, _: *const u64, _: *const u64) -> HRESULT {
        self.progress.state()
    }
    unsafe fn SetCompleted(&self, _: *const u64, _: *const u64) -> HRESULT {
        self.progress.state()
    }
}

impl IArchiveOpenVolumeCallback_Impl for OpenCallback_Impl {
    unsafe fn GetProperty(&self, prop: u32, value: *mut PropVariant) -> HRESULT {
        value.write(match (&self.file, prop) {
            (Some(f), kpidName) => PropVariant::str(&f.file_name().unwrap_or_default().to_string_lossy()),
            _ => PropVariant::default(),
        });
        S_OK
    }

    unsafe fn GetStream(&self, name: *const u16, stream: *mut *mut c_void) -> HRESULT {
        *stream = std::ptr::null_mut();
        let Some(file) = &self.file else { return S_FALSE };
        // The name comes from the archive, so only a plain sibling file name is accepted.
        let name = PCWSTR(name).to_string().unwrap_or_default();
        if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." {
            return S_FALSE;
        }
        match File::open(file.with_file_name(name)) {
            Ok(f) => {
                let s: IInStream = InFile { file: Mutex::new(f), error: self.error.clone() }.into();
                *stream = s.into_raw();
                S_OK
            }
            Err(_) => S_FALSE,
        }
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

/// What an inner archive reads from. It must outlive the inner archive.
#[allow(dead_code)]
enum Backing {
    Temp(TempPath),
    Outer(Box<Archive>),
}

pub struct Archive {
    raw: IInArchive,
    entries: Arc<Vec<Entry>>,
    password: Option<String>,
    code_page: Option<u32>,
    is_zip: bool,
    legacy_names: bool,
    _backing: Vec<Backing>,
}

// SAFETY: 7-Zip handlers have no thread affinity. `Archive` is not `Sync`, so calls never overlap.
unsafe impl Send for Archive {}

impl Drop for Archive {
    fn drop(&mut self) {
        unsafe {
            let _ = self.raw.Close();
        }
    }
}

enum Source<'a> {
    File(&'a Path),
    Stream(IInStream),
}

impl Engine {
    /// Opens an archive. TAR inside a compressor (.tar.gz) and split files (.001) open in one step.
    pub fn open(&self, file: &Path, options: &OpenOptions) -> Result<Archive> {
        // Fail early with a real I/O error instead of "unsupported".
        if File::open(file)?.metadata()?.is_dir() {
            return Err(Error::Unsupported);
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.open_layer(Source::File(file), &name, options, 0)
    }

    fn open_layer(&self, source: Source, name: &str, options: &OpenOptions, depth: u32) -> Result<Archive> {
        for handler in self.candidates(name) {
            let Some(raw) = self.try_open(handler, &source, options, options.code_page)? else { continue };
            let mut archive = Archive {
                entries: Arc::new(read_entries(&raw, name)?),
                raw,
                password: options.password.clone(),
                code_page: options.code_page,
                is_zip: handler.name == "zip",
                legacy_names: options.code_page.is_some(),
                _backing: Vec::new(),
            };
            if archive.is_zip && options.code_page.is_none() {
                self.fix_names(&mut archive, handler, &source, name, options)?;
            }
            if depth < 3 && archive.entries.len() == 1 {
                return self.unwrap_layer(archive, handler, name, options, depth);
            }
            return Ok(archive);
        }
        Err(Error::Unsupported)
    }

    fn try_open(
        &self,
        handler: &Handler,
        source: &Source,
        options: &OpenOptions,
        code_page: Option<u32>,
    ) -> Result<Option<IInArchive>> {
        let raw: IInArchive = self.create(&handler.clsid)?;
        if let (Some(cp), true) = (code_page, handler.name == "zip") {
            let setter: ISetProperties = raw.cast().map_err(|e| Error::Failed(e.code()))?;
            let name = windows_core::w!("cp");
            check(unsafe { setter.SetProperties(&name.0, &PropVariant::u32(cp), 1) })?;
        }
        let error = IoSlot::default();
        let (stream, file) = match source {
            Source::File(f) => (
                InFile { file: Mutex::new(File::open(f)?), error: error.clone() }.into(),
                Some(f.to_path_buf()),
            ),
            Source::Stream(s) => {
                check(unsafe { s.Seek(0, 0, std::ptr::null_mut()) })?;
                (s.clone(), None)
            }
        };
        let asked = Arc::new(AtomicBool::new(false));
        let callback: IArchiveOpenCallback = OpenCallback {
            file,
            password: options.password.clone(),
            asked: asked.clone(),
            progress: options.progress.clone(),
            error: error.clone(),
        }
        .into();
        let max_check = 1u64 << 20;
        let hr = unsafe { raw.Open(stream.as_raw(), &max_check, callback.as_raw()) };
        if hr == S_OK {
            return Ok(Some(raw));
        }
        if options.progress.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if let Some(e) = error.lock().unwrap().take() {
            return Err(e.into());
        }
        if asked.load(Ordering::Relaxed) {
            return Err(if options.password.is_some() { Error::WrongPassword } else { Error::PasswordRequired });
        }
        Ok(None)
    }

    /// Old ZIP files do not say which code page their names use.
    fn fix_names(
        &self,
        archive: &mut Archive,
        handler: &Handler,
        source: &Source,
        name: &str,
        options: &OpenOptions,
    ) -> Result<()> {
        if archive.entries.iter().all(|e| e.path.is_ascii()) {
            return Ok(());
        }
        let Some(raw) = self.try_open(handler, source, options, Some(encoding::LATIN1))? else { return Ok(()) };
        // Names that change with the code page are the ones without the UTF-8 flag.
        let mut bytes = Vec::new();
        for (e, latin) in archive.entries.iter().zip(read_entries(&raw, name)?) {
            if e.path != latin.path {
                bytes.extend(latin.path.chars().map(|c| c as u32 as u8));
                bytes.push(b'\n');
            }
        }
        if bytes.is_empty() {
            return Ok(());
        }
        archive.legacy_names = true;
        let Some(cp) = encoding::detect(&bytes) else { return Ok(()) };
        if let Some(raw) = self.try_open(handler, source, options, Some(cp))? {
            archive.entries = Arc::new(read_entries(&raw, name)?);
            archive.raw = raw;
            archive.code_page = Some(cp);
        }
        Ok(())
    }

    fn unwrap_layer(
        &self,
        archive: Archive,
        handler: &Handler,
        name: &str,
        options: &OpenOptions,
        depth: u32,
    ) -> Result<Archive> {
        let inner = archive.entries[0].path.clone();
        if handler.name == "split" {
            let Ok(getter) = archive.raw.cast::<IInArchiveGetStream>() else { return Ok(archive) };
            let mut raw = std::ptr::null_mut();
            if unsafe { getter.GetStream(0, &mut raw) } != S_OK || raw.is_null() {
                return Ok(archive);
            }
            let stream = unsafe { ISequentialInStream::from_raw(raw) };
            let Ok(stream) = stream.cast::<IInStream>() else { return Ok(archive) };
            return match self.open_layer(Source::Stream(stream), &inner, options, depth + 1) {
                Ok(mut a) => {
                    a._backing.push(Backing::Outer(Box::new(archive)));
                    Ok(a)
                }
                Err(Error::Unsupported) => Ok(archive),
                Err(e) => Err(e),
            };
        }

        let ext = Path::new(name).extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let is_tar = inner.to_lowercase().ends_with(".tar") || TAR_SHORTCUTS.contains(&ext.as_str());
        if !COMPRESSORS.contains(&handler.name.as_str()) || !is_tar {
            return Ok(archive);
        }
        let dir = tempfile::Builder::new().prefix("zipdori-").tempdir()?;
        options.progress.begin_phase(0, 2);
        let report = archive.extract(dir.path(), &ExtractOptions::default(), options.progress.clone())?;
        if !report.errors.is_empty() {
            return Err(Error::Damaged);
        }
        let made = std::fs::read_dir(dir.path())?.next().ok_or(Error::Damaged)??.path();
        // Move out of the folder so a single guard deletes everything.
        let temp = tempfile::Builder::new().prefix("zipdori-").suffix(".tar").tempfile()?.into_temp_path();
        std::fs::rename(&made, &temp)?;
        let opened = self.open_layer(Source::File(&temp), "x.tar", options, depth + 1);
        options.progress.begin_phase(1, 2);
        match opened {
            Ok(mut a) => {
                a._backing.push(Backing::Temp(temp));
                Ok(a)
            }
            Err(Error::Unsupported) => {
                options.progress.begin_phase(0, 1);
                Ok(archive)
            }
            Err(e) => Err(e),
        }
    }
}

fn read_entries(raw: &IInArchive, name: &str) -> Result<Vec<Entry>> {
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
                    .unwrap_or_else(|| Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned()),
                is_dir: prop(index, kpidIsDir)?.as_bool(),
                size: prop(index, kpidSize)?.as_u64().unwrap_or(0),
                packed_size: prop(index, kpidPackSize)?.as_u64(),
                modified: prop(index, kpidMTime)?.as_filetime().and_then(|t| {
                    let since_1601 = Duration::new(t / 10_000_000, (t % 10_000_000) as u32 * 100);
                    SystemTime::UNIX_EPOCH.checked_add(since_1601.checked_sub(Duration::from_secs(EPOCH_DIFF))?)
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

    /// True for ZIP names whose code page had to be guessed or forced.
    pub fn has_legacy_names(&self) -> bool {
        self.legacy_names
    }

    /// Code page used for ZIP names, when one was detected or forced.
    pub fn code_page(&self) -> Option<u32> {
        self.code_page
    }

    /// True when everything sits inside one top-level file or folder.
    pub fn has_single_root(&self) -> bool {
        let mut roots = self.entries.iter().filter_map(|e| {
            path::sanitize(&e.path)?.components().next().map(|c| c.as_os_str().to_ascii_lowercase())
        });
        match roots.next() {
            Some(first) => roots.all(|r| r == first),
            None => false,
        }
    }

    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    pub fn set_password(&mut self, password: Option<String>) {
        self.password = password;
    }

    /// Encrypted contents need a password that opening alone does not ask for.
    pub fn needs_password(&self) -> bool {
        self.password.is_none() && self.entries.iter().any(|e| e.encrypted)
    }

    /// Decrypts the smallest encrypted item in memory to see whether the password fits.
    pub fn check_password(&self, progress: Arc<Progress>) -> Result<bool> {
        let files = self.entries.iter().filter(|e| e.encrypted && !e.is_dir && e.size > 0);
        let Some(e) = files.min_by_key(|e| e.size) else { return Ok(true) };
        let options = ExtractOptions { indices: Some(vec![e.index]), ..Default::default() };
        let report = self.run(Path::new(""), &options, true, progress)?;
        Ok(!report.errors.iter().any(|(_, k)| *k == ItemError::WrongPassword))
    }

    /// Extracts to `dest`. Damaged items are listed in the report while the rest still gets extracted.
    pub fn extract(&self, dest: &Path, options: &ExtractOptions, progress: Arc<Progress>) -> Result<Report> {
        std::fs::create_dir_all(dest)?;
        // Canonical form is a verbatim path, which also lifts the 260-character limit.
        self.run(&dest.canonicalize()?, options, false, progress)
    }

    fn run(&self, dest: &Path, options: &ExtractOptions, test: bool, progress: Arc<Progress>) -> Result<Report> {
        let indices = options.indices.as_ref().map(|list| {
            let mut v = list.clone();
            v.sort_unstable();
            v.dedup();
            v
        });
        let (ptr, count) = match &indices {
            Some(v) if v.is_empty() => return Ok(Report::default()),
            Some(v) => (v.as_ptr(), v.len() as u32),
            None => (std::ptr::null(), u32::MAX),
        };

        let shared = Arc::new(Shared {
            state: Mutex::default(),
            asked: AtomicBool::new(false),
            error: IoSlot::default(),
        });
        let callback: IArchiveExtractCallback = ExtractCallback {
            dest: dest.to_path_buf(),
            entries: self.entries.clone(),
            password: self.password.clone(),
            strip: options.strip,
            zone: options.zone.clone(),
            on_conflict: options.on_conflict.clone(),
            progress: progress.clone(),
            shared: shared.clone(),
        }
        .into();
        let hr = unsafe { self.raw.Extract(ptr, count, test as i32, callback.as_raw()) };

        let mut state = shared.state.lock().unwrap();
        // Anything still open was interrupted, so remove the partial file.
        state.discard();
        if progress.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if let Some(e) = shared.error.lock().unwrap().take() {
            return Err(e.into());
        }
        if self.password.is_none() && shared.asked.load(Ordering::Relaxed) {
            return Err(Error::PasswordRequired);
        }
        check(hr)?;
        Ok(std::mem::take(&mut state.report))
    }
}

struct Output {
    file: Arc<Mutex<File>>,
    /// Where the data is being written now.
    path: PathBuf,
    /// Existing file to replace once the new data is complete.
    replaces: Option<PathBuf>,
}

#[derive(Default)]
struct State {
    index: usize,
    output: Option<Output>,
    /// Files made by this run, so names that repeat inside one archive never ask the user.
    written: HashSet<String>,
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
    entries: Arc<Vec<Entry>>,
    password: Option<String>,
    strip: usize,
    zone: Option<Vec<u8>>,
    on_conflict: Option<OnConflict>,
    progress: Arc<Progress>,
    shared: Arc<Shared>,
}

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl ExtractCallback {
    fn open_output(&self, index: u32, state: &mut State) -> std::io::Result<Option<IOutStream>> {
        let entry = &self.entries[index as usize];
        let Some(relative) = path::sanitize(&entry.path) else {
            state.report.errors.push((entry.path.clone(), ItemError::UnsafePath));
            return Ok(None);
        };
        let relative: PathBuf = relative.components().skip(self.strip).collect();
        if relative.as_os_str().is_empty() {
            return Ok(None);
        }
        self.progress.set_current(&entry.path);
        let target = self.dest.join(relative);
        if entry.is_dir {
            std::fs::create_dir_all(target)?;
            return Ok(None);
        }
        let parent = target.parent().unwrap_or(&self.dest).to_path_buf();
        std::fs::create_dir_all(&parent)?;

        let decision = match (&self.on_conflict, std::fs::symlink_metadata(&target)) {
            (Some(ask), Ok(old)) if old.is_file() && !state.written.contains(&key(&target)) => ask(&Conflict {
                path: target.clone(),
                old_size: old.len(),
                old_modified: old.modified().ok(),
                new_size: entry.size,
                new_modified: entry.modified,
            }),
            _ => Decision::KeepBoth,
        };
        let output = match decision {
            Decision::KeepBoth => {
                let (file, path) = path::create_unique(&target)?;
                state.written.insert(key(&path));
                Output { file: Arc::new(Mutex::new(file)), path, replaces: None }
            }
            Decision::Overwrite => {
                // The old file stays intact until the new one is complete.
                let (file, path) = path::create_unique(&parent.join(".zipdori.tmp"))?;
                Output { file: Arc::new(Mutex::new(file)), path, replaces: Some(target) }
            }
            Decision::Skip => {
                state.report.skipped += 1;
                return Ok(None);
            }
            Decision::Cancel => {
                self.progress.cancel();
                return Ok(None);
            }
        };
        let stream = OutFile { file: output.file.clone(), error: self.shared.error.clone() }.into();
        state.output = Some(output);
        Ok(Some(stream))
    }

    fn finish(&self, o: Output, entry: &Entry) -> std::io::Result<()> {
        if let Some(zone) = &self.zone {
            let mut stream = o.path.clone().into_os_string();
            stream.push(":Zone.Identifier");
            // FAT and exFAT drives have no streams; nothing can be recorded there.
            let _ = FileOptions::new().write(true).create(true).truncate(true).open(stream).and_then(|mut f| {
                std::io::Write::write_all(&mut f, zone)
            });
        }
        if let Some(t) = entry.modified {
            let _ = o.file.lock().unwrap().set_modified(t);
        }
        // 7-Zip has released its stream by now, so this closes the handle.
        drop(o.file);
        if let Some(target) = o.replaces {
            if let Ok(meta) = std::fs::metadata(&target) {
                let mut p = meta.permissions();
                if p.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    p.set_readonly(false);
                    std::fs::set_permissions(&target, p)?;
                }
            }
            if let Err(e) = std::fs::rename(&o.path, &target) {
                let _ = std::fs::remove_file(&o.path);
                return Err(e);
            }
        }
        Ok(())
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
            Ok(None) => self.progress.state(),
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
                if let Err(e) = self.finish(o, entry) {
                    self.shared.error.lock().unwrap().get_or_insert(e);
                    return E_FAIL;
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
