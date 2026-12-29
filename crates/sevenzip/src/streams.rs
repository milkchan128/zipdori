#![allow(non_snake_case)]
use crate::ffi::*;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};
use windows_core::{implement, HRESULT};

/// First I/O failure, kept because 7-Zip only passes HRESULTs back.
pub type IoSlot = Arc<Mutex<Option<std::io::Error>>>;

fn fail(slot: &IoSlot, e: std::io::Error) -> HRESULT {
    let hr = e.raw_os_error().map_or(E_FAIL, |c| HRESULT::from_win32(c as u32));
    slot.lock().unwrap().get_or_insert(e);
    hr
}

fn seek(file: &Mutex<File>, slot: &IoSlot, offset: i64, origin: u32, position: *mut u64) -> HRESULT {
    let to = match origin {
        0 if offset >= 0 => SeekFrom::Start(offset as u64),
        1 => SeekFrom::Current(offset),
        2 => SeekFrom::End(offset),
        _ => return E_INVALIDARG,
    };
    match file.lock().unwrap().seek(to) {
        Ok(p) => {
            if !position.is_null() {
                unsafe { *position = p };
            }
            S_OK
        }
        Err(e) => fail(slot, e),
    }
}

#[implement(IInStream)]
pub struct InFile {
    pub file: Mutex<File>,
    pub error: IoSlot,
}

impl ISequentialInStream_Impl for InFile_Impl {
    unsafe fn Read(&self, data: *mut u8, size: u32, processed: *mut u32) -> HRESULT {
        if !processed.is_null() {
            *processed = 0;
        }
        if size == 0 {
            return S_OK;
        }
        let buf = std::slice::from_raw_parts_mut(data, size as usize);
        loop {
            match self.file.lock().unwrap().read(buf) {
                Ok(n) => {
                    if !processed.is_null() {
                        *processed = n as u32;
                    }
                    return S_OK;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return fail(&self.error, e),
            }
        }
    }
}

impl IInStream_Impl for InFile_Impl {
    unsafe fn Seek(&self, offset: i64, origin: u32, position: *mut u64) -> HRESULT {
        seek(&self.file, &self.error, offset, origin, position)
    }
}

#[implement(IOutStream)]
pub struct OutFile {
    pub file: Arc<Mutex<File>>,
    pub error: IoSlot,
}

impl ISequentialOutStream_Impl for OutFile_Impl {
    unsafe fn Write(&self, data: *const u8, size: u32, processed: *mut u32) -> HRESULT {
        if !processed.is_null() {
            *processed = 0;
        }
        if size == 0 {
            return S_OK;
        }
        match self.file.lock().unwrap().write_all(std::slice::from_raw_parts(data, size as usize)) {
            Ok(()) => {
                if !processed.is_null() {
                    *processed = size;
                }
                S_OK
            }
            Err(e) => fail(&self.error, e),
        }
    }
}

impl IOutStream_Impl for OutFile_Impl {
    unsafe fn Seek(&self, offset: i64, origin: u32, position: *mut u64) -> HRESULT {
        seek(&self.file, &self.error, offset, origin, position)
    }
    unsafe fn SetSize(&self, size: u64) -> HRESULT {
        match self.file.lock().unwrap().set_len(size) {
            Ok(()) => S_OK,
            Err(e) => fail(&self.error, e),
        }
    }
}
