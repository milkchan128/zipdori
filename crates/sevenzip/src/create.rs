#![allow(non_snake_case, non_upper_case_globals)]
use crate::ffi::*;
use crate::streams::*;
use crate::{check, path, Engine, Error, Progress, Result};
use std::ffi::c_void;
use std::fs::{File, Metadata};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows_core::{implement, Interface, BSTR, GUID, HRESULT, HSTRING};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
}

impl Format {
    fn clsid(self) -> GUID {
        GUID::from_u128(match self {
            Format::Zip => 0x23170F69_40C1_278A_1000_000110010000,
            Format::SevenZip => 0x23170F69_40C1_278A_1000_000110070000,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Fast,
    Normal,
    Small,
}

#[derive(Debug, Clone)]
pub struct CreateOptions {
    pub format: Format,
    pub level: Level,
    pub password: Option<String>,
}

struct Source {
    disk: PathBuf,
    name: String,
    meta: Metadata,
}

/// Links and junctions are skipped: following them can loop or pull in unrelated folders.
fn collect(disk: PathBuf, name: String, out: &mut Vec<Source>, progress: &Progress) -> Result<()> {
    if progress.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let meta = std::fs::symlink_metadata(&disk)?;
    if meta.is_symlink() || (meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0) {
        return Ok(());
    }
    if meta.is_dir() {
        let mut children = std::fs::read_dir(&disk)?.collect::<std::io::Result<Vec<_>>>()?;
        children.sort_by_key(|c| c.file_name());
        out.push(Source { disk, name: name.clone(), meta });
        for c in children {
            collect(c.path(), format!("{name}\\{}", c.file_name().to_string_lossy()), out, progress)?;
        }
    } else {
        out.push(Source { disk, name, meta });
    }
    Ok(())
}

impl Engine {
    /// Compresses `inputs` and returns the final path, which gets a number when `target` is taken.
    pub fn create_archive(
        &self,
        target: &Path,
        inputs: &[PathBuf],
        options: &CreateOptions,
        progress: Arc<Progress>,
    ) -> Result<PathBuf> {
        if options.format == Format::Zip {
            if let Some(p) = &options.password {
                if !p.bytes().all(|b| (b' '..=b'~').contains(&b)) {
                    return Err(Error::PasswordNotAscii);
                }
            }
        }
        let mut sources = Vec::new();
        for input in inputs {
            let input = std::path::absolute(input)?;
            let name = input.file_name().ok_or(Error::Failed(E_INVALIDARG))?.to_string_lossy().into_owned();
            collect(input, name, &mut sources, &progress)?;
        }

        let archive: IOutArchive = self.create(&options.format.clsid())?;
        configure(&archive, options)?;

        // Created only after scanning, so the archive never contains itself.
        let (file, path) = path::create_unique(&std::path::absolute(target)?)?;
        let error = IoSlot::default();
        let count = sources.len() as u32;
        let result = {
            let stream: IOutStream = OutFile { file: Arc::new(Mutex::new(file)), error: error.clone() }.into();
            let callback: IArchiveUpdateCallback =
                UpdateCallback { sources, password: options.password.clone(), progress, error: error.clone() }.into();
            check(unsafe { archive.UpdateItems(stream.as_raw(), count, callback.as_raw()) })
        };
        drop(archive);
        let result = match error.lock().unwrap().take() {
            Some(e) => Err(e.into()),
            None => result,
        };
        if result.is_err() {
            let _ = std::fs::remove_file(&path);
        }
        result.map(|()| path)
    }
}

fn configure(archive: &IOutArchive, options: &CreateOptions) -> Result<()> {
    let level = match options.level {
        Level::Fast => 1,
        Level::Normal => 5,
        Level::Small => 9,
    };
    let mut props = vec![("x", PropVariant::u32(level))];
    match options.format {
        Format::Zip => {
            props.push(("cu", PropVariant::bool(true)));
            if options.password.is_some() {
                props.push(("em", PropVariant::str("AES256")));
            }
        }
        Format::SevenZip if options.password.is_some() => props.push(("he", PropVariant::bool(true))),
        Format::SevenZip => {}
    }
    let names: Vec<HSTRING> = props.iter().map(|(n, _)| HSTRING::from(*n)).collect();
    let name_ptrs: Vec<*const u16> = names.iter().map(|n| n.as_ptr()).collect();
    let values: Vec<PropVariant> = props.into_iter().map(|(_, v)| v).collect();
    let setter: ISetProperties = archive.cast().map_err(|e| Error::Failed(e.code()))?;
    check(unsafe { setter.SetProperties(name_ptrs.as_ptr(), values.as_ptr(), values.len() as u32) })
}

#[implement(IArchiveUpdateCallback, ICryptoGetTextPassword2)]
struct UpdateCallback {
    sources: Vec<Source>,
    password: Option<String>,
    progress: Arc<Progress>,
    error: IoSlot,
}

impl IProgress_Impl for UpdateCallback_Impl {
    unsafe fn SetTotal(&self, total: u64) -> HRESULT {
        self.progress.on_total(total)
    }
    unsafe fn SetCompleted(&self, completed: *const u64) -> HRESULT {
        self.progress.on_completed(completed)
    }
}

impl IArchiveUpdateCallback_Impl for UpdateCallback_Impl {
    unsafe fn GetUpdateItemInfo(&self, _: u32, new_data: *mut i32, new_props: *mut i32, index: *mut u32) -> HRESULT {
        if let Some(v) = new_data.as_mut() {
            *v = 1;
        }
        if let Some(v) = new_props.as_mut() {
            *v = 1;
        }
        if let Some(v) = index.as_mut() {
            *v = u32::MAX;
        }
        S_OK
    }

    unsafe fn GetProperty(&self, index: u32, prop: u32, value: *mut PropVariant) -> HRESULT {
        let Some(s) = self.sources.get(index as usize) else { return E_INVALIDARG };
        let v = match prop {
            kpidPath => PropVariant::str(&s.name),
            kpidIsDir => PropVariant::bool(s.meta.is_dir()),
            kpidSize if !s.meta.is_dir() => PropVariant::u64(s.meta.len()),
            kpidAttrib => PropVariant::u32(s.meta.file_attributes()),
            kpidMTime => PropVariant::filetime(s.meta.last_write_time()),
            kpidIsAnti => PropVariant::bool(false),
            _ => PropVariant::default(),
        };
        value.write(v);
        S_OK
    }

    unsafe fn GetStream(&self, index: u32, stream: *mut *mut c_void) -> HRESULT {
        *stream = std::ptr::null_mut();
        if self.progress.is_cancelled() {
            return E_ABORT;
        }
        let Some(s) = self.sources.get(index as usize) else { return E_INVALIDARG };
        if s.meta.is_dir() {
            return S_OK;
        }
        self.progress.set_current(&s.name);
        match File::open(&s.disk) {
            Ok(f) => {
                let input: IInStream = InFile { file: Mutex::new(f), error: self.error.clone() }.into();
                *stream = input.into_raw();
                S_OK
            }
            Err(e) => {
                self.error.lock().unwrap().get_or_insert(e);
                E_FAIL
            }
        }
    }

    unsafe fn SetOperationResult(&self, _: i32) -> HRESULT {
        S_OK
    }
}

impl ICryptoGetTextPassword2_Impl for UpdateCallback_Impl {
    unsafe fn CryptoGetTextPassword2(&self, defined: *mut i32, out: *mut *const u16) -> HRESULT {
        *defined = self.password.is_some() as i32;
        *out = match &self.password {
            Some(p) => BSTR::from(p.as_str()).into_raw(),
            None => std::ptr::null(),
        };
        S_OK
    }
}
