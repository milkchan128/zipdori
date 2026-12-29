//! Safe wrapper around the official `7z.dll`.
mod create;
pub mod encoding;
mod extract;
mod ffi;
pub mod path;
mod streams;

pub use create::{CreateOptions, Format, Level};
pub use extract::{Archive, Conflict, Decision, Entry, ExtractOptions, ItemError, OpenOptions, Report};

use ffi::*;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_core::{s, Interface, GUID, HRESULT, HSTRING};

#[derive(Debug)]
pub enum Error {
    /// The engine file is missing or damaged.
    Engine(String),
    /// Not an archive, or a format 7-Zip does not know.
    Unsupported,
    PasswordRequired,
    WrongPassword,
    Damaged,
    /// ZIP passwords may only contain printable ASCII characters.
    PasswordNotAscii,
    Cancelled,
    Io(std::io::Error),
    Failed(HRESULT),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Engine(m) => write!(f, "engine: {m}"),
            Error::Unsupported => f.write_str("unsupported archive"),
            Error::PasswordRequired => f.write_str("password required"),
            Error::WrongPassword => f.write_str("wrong password"),
            Error::Damaged => f.write_str("damaged archive"),
            Error::PasswordNotAscii => f.write_str("ZIP passwords must be ASCII"),
            Error::Cancelled => f.write_str("cancelled"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Failed(h) => write!(f, "7-Zip error 0x{:08X}", h.0),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// Shared between the worker (7-Zip callbacks) and whoever displays progress.
#[derive(Default)]
pub struct Progress {
    total: AtomicU64,
    done: AtomicU64,
    cancelled: AtomicBool,
    phase: AtomicU32,
    phases: AtomicU32,
    current: Mutex<String>,
}

impl Progress {
    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }
    pub fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }
    /// Overall fraction (0 to 1) across every phase of the operation.
    pub fn fraction(&self) -> f64 {
        let part = match self.total() {
            0 => 0.0,
            t => (self.done() as f64 / t as f64).min(1.0),
        };
        let phases = self.phases.load(Ordering::Relaxed).max(1) as f64;
        ((self.phase.load(Ordering::Relaxed) as f64 + part) / phases).min(1.0)
    }
    /// Moves to phase `index` of `count`, for work that needs several 7-Zip passes.
    fn begin_phase(&self, index: u32, count: u32) {
        self.total.store(0, Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
        self.phases.store(count, Ordering::Relaxed);
        self.phase.store(index, Ordering::Relaxed);
    }
    pub fn current(&self) -> String {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
    fn set_current(&self, name: &str) {
        let mut c = self.current.lock().unwrap_or_else(|e| e.into_inner());
        c.clear();
        c.push_str(name);
    }
    fn on_total(&self, total: u64) -> HRESULT {
        self.total.store(total, Ordering::Relaxed);
        self.state()
    }
    unsafe fn on_completed(&self, done: *const u64) -> HRESULT {
        if let Some(d) = done.as_ref() {
            self.done.store(*d, Ordering::Relaxed);
        }
        self.state()
    }
    fn state(&self) -> HRESULT {
        if self.is_cancelled() { E_ABORT } else { S_OK }
    }
}

struct Handler {
    name: String,
    clsid: GUID,
    extensions: Vec<String>,
    has_signature: bool,
}

pub struct Engine {
    create_object: CreateObject,
    handlers: Vec<Handler>,
}

impl Engine {
    /// `dll` must be absolute so Windows never searches other folders for it.
    pub fn load(dll: &Path) -> Result<Self> {
        if !dll.is_absolute() {
            return Err(Error::Engine("path must be absolute".into()));
        }
        // The library stays loaded for the lifetime of the process.
        unsafe {
            let module = LoadLibraryW(&HSTRING::from(dll)).map_err(|e| Error::Engine(e.message()))?;
            let missing = || Error::Engine("missing export".into());
            let create_object: CreateObject =
                std::mem::transmute(GetProcAddress(module, s!("CreateObject")).ok_or_else(missing)?);
            let count_formats: GetNumberOfFormats =
                std::mem::transmute(GetProcAddress(module, s!("GetNumberOfFormats")).ok_or_else(missing)?);
            let handler_prop: GetHandlerProperty2 =
                std::mem::transmute(GetProcAddress(module, s!("GetHandlerProperty2")).ok_or_else(missing)?);

            let mut count = 0;
            check(count_formats(&mut count))?;
            let handlers = (0..count)
                .filter_map(|i| {
                    let mut name = PropVariant::default();
                    let mut id = PropVariant::default();
                    let mut ext = PropVariant::default();
                    let (mut sig, mut multi) = (PropVariant::default(), PropVariant::default());
                    check(handler_prop(i, 0, &mut name)).ok()?;
                    check(handler_prop(i, 1, &mut id)).ok()?;
                    check(handler_prop(i, 2, &mut ext)).ok()?;
                    check(handler_prop(i, 6, &mut sig)).ok()?;
                    check(handler_prop(i, 7, &mut multi)).ok()?;
                    Some(Handler {
                        name: name.as_string()?.to_lowercase(),
                        clsid: id.as_guid()?,
                        extensions: ext.as_string().unwrap_or_default().split(' ').map(str::to_owned).collect(),
                        has_signature: !sig.is_empty() || !multi.is_empty(),
                    })
                })
                .collect();
            Ok(Self { create_object, handlers })
        }
    }

    fn create<T: Interface>(&self, clsid: &GUID) -> Result<T> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        unsafe {
            check((self.create_object)(clsid, &T::IID, &mut raw))?;
            if raw.is_null() {
                return Err(Error::Failed(E_FAIL));
            }
            Ok(T::from_raw(raw))
        }
    }

    /// Handlers whose extension matches come first; the rest follow so renamed archives still open.
    /// The rest need a signature: Base64, for one, would accept almost any text file.
    fn candidates(&self, name: &str) -> Vec<&Handler> {
        let ext = Path::new(name).extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let (mut first, rest): (Vec<_>, Vec<_>) = self.handlers.iter().partition(|h| h.extensions.contains(&ext));
        first.extend(rest.into_iter().filter(|h| h.has_signature));
        first
    }
}

fn check(hr: HRESULT) -> Result<()> {
    match hr {
        S_OK => Ok(()),
        E_ABORT => Err(Error::Cancelled),
        S_FALSE => Err(Error::Unsupported),
        _ => Err(Error::Failed(hr)),
    }
}
