//! 7-Zip COM interfaces. Method order and signatures must match 7-Zip's IArchive.h.
#![allow(non_snake_case, non_upper_case_globals, dead_code, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use windows_core::{interface, IUnknown, IUnknown_Vtbl, BSTR, GUID, HRESULT};

pub const S_OK: HRESULT = HRESULT(0);
pub const S_FALSE: HRESULT = HRESULT(1);
pub const E_ABORT: HRESULT = HRESULT(0x80004004u32 as i32);
pub const E_FAIL: HRESULT = HRESULT(0x80004005u32 as i32);
pub const E_INVALIDARG: HRESULT = HRESULT(0x80070057u32 as i32);

pub const kpidPath: u32 = 3;
pub const kpidName: u32 = 4;
pub const kpidIsDir: u32 = 6;
pub const kpidSize: u32 = 7;
pub const kpidPackSize: u32 = 8;
pub const kpidAttrib: u32 = 9;
pub const kpidMTime: u32 = 12;
pub const kpidEncrypted: u32 = 15;
pub const kpidIsAnti: u32 = 21;

const VT_EMPTY: u16 = 0;
const VT_BSTR: u16 = 8;
const VT_BOOL: u16 = 11;
const VT_UI4: u16 = 19;
const VT_UI8: u16 = 21;
const VT_FILETIME: u16 = 64;

/// The subset of PROPVARIANT that 7-Zip uses. The layout is 24 bytes on x64.
#[repr(C)]
pub struct PropVariant {
    vt: u16,
    reserved: [u16; 3],
    value: u64,
    padding: u64,
}

const _: () = assert!(std::mem::size_of::<PropVariant>() == 24);

impl Default for PropVariant {
    fn default() -> Self {
        Self::new(VT_EMPTY, 0)
    }
}

impl PropVariant {
    fn new(vt: u16, value: u64) -> Self {
        Self { vt, reserved: [0; 3], value, padding: 0 }
    }
    pub fn bool(v: bool) -> Self {
        Self::new(VT_BOOL, if v { 0xFFFF } else { 0 })
    }
    pub fn u32(v: u32) -> Self {
        Self::new(VT_UI4, v as u64)
    }
    pub fn u64(v: u64) -> Self {
        Self::new(VT_UI8, v)
    }
    pub fn filetime(v: u64) -> Self {
        Self::new(VT_FILETIME, v)
    }
    pub fn str(v: &str) -> Self {
        Self::new(VT_BSTR, BSTR::from(v).into_raw() as u64)
    }

    pub fn is_empty(&self) -> bool {
        self.vt == VT_EMPTY
    }
    pub fn as_bool(&self) -> bool {
        self.vt == VT_BOOL && self.value as u16 != 0
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self.vt {
            VT_UI4 => Some(self.value as u32 as u64),
            VT_UI8 => Some(self.value),
            _ => None,
        }
    }
    pub fn as_filetime(&self) -> Option<u64> {
        (self.vt == VT_FILETIME).then_some(self.value)
    }
    pub fn as_string(&self) -> Option<String> {
        if self.vt != VT_BSTR {
            return None;
        }
        // Borrowed: `Drop` still owns the string.
        let s = ManuallyDrop::new(unsafe { BSTR::from_raw(self.value as *const u16) });
        Some(String::from_utf16_lossy(&s))
    }
}

impl Drop for PropVariant {
    fn drop(&mut self) {
        if self.vt == VT_BSTR {
            drop(unsafe { BSTR::from_raw(self.value as *const u16) });
        }
    }
}

#[interface("23170F69-40C1-278A-0000-000000050000")]
pub unsafe trait IProgress: IUnknown {
    pub fn SetTotal(&self, total: u64) -> HRESULT;
    pub fn SetCompleted(&self, completed: *const u64) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000300010000")]
pub unsafe trait ISequentialInStream: IUnknown {
    pub fn Read(&self, data: *mut u8, size: u32, processed: *mut u32) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000300020000")]
pub unsafe trait ISequentialOutStream: IUnknown {
    pub fn Write(&self, data: *const u8, size: u32, processed: *mut u32) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000300030000")]
pub unsafe trait IInStream: ISequentialInStream {
    pub fn Seek(&self, offset: i64, origin: u32, position: *mut u64) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000300040000")]
pub unsafe trait IOutStream: ISequentialOutStream {
    pub fn Seek(&self, offset: i64, origin: u32, position: *mut u64) -> HRESULT;
    pub fn SetSize(&self, size: u64) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000500100000")]
pub unsafe trait ICryptoGetTextPassword: IUnknown {
    pub fn CryptoGetTextPassword(&self, password: *mut *const u16) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000500110000")]
pub unsafe trait ICryptoGetTextPassword2: IUnknown {
    pub fn CryptoGetTextPassword2(&self, defined: *mut i32, password: *mut *const u16) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600030000")]
pub unsafe trait ISetProperties: IUnknown {
    pub fn SetProperties(&self, names: *const *const u16, values: *const PropVariant, count: u32) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600100000")]
pub unsafe trait IArchiveOpenCallback: IUnknown {
    pub fn SetTotal(&self, files: *const u64, bytes: *const u64) -> HRESULT;
    pub fn SetCompleted(&self, files: *const u64, bytes: *const u64) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600200000")]
pub unsafe trait IArchiveExtractCallback: IProgress {
    pub fn GetStream(&self, index: u32, stream: *mut *mut c_void, ask_mode: i32) -> HRESULT;
    pub fn PrepareOperation(&self, ask_mode: i32) -> HRESULT;
    pub fn SetOperationResult(&self, result: i32) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600300000")]
pub unsafe trait IArchiveOpenVolumeCallback: IUnknown {
    pub fn GetProperty(&self, prop: u32, value: *mut PropVariant) -> HRESULT;
    pub fn GetStream(&self, name: *const u16, stream: *mut *mut c_void) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600400000")]
pub unsafe trait IInArchiveGetStream: IUnknown {
    pub fn GetStream(&self, index: u32, stream: *mut *mut c_void) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600800000")]
pub unsafe trait IArchiveUpdateCallback: IProgress {
    pub fn GetUpdateItemInfo(&self, index: u32, new_data: *mut i32, new_props: *mut i32, index_in_archive: *mut u32) -> HRESULT;
    pub fn GetProperty(&self, index: u32, prop: u32, value: *mut PropVariant) -> HRESULT;
    pub fn GetStream(&self, index: u32, stream: *mut *mut c_void) -> HRESULT;
    pub fn SetOperationResult(&self, result: i32) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600600000")]
pub unsafe trait IInArchive: IUnknown {
    pub fn Open(&self, stream: *mut c_void, max_check: *const u64, callback: *mut c_void) -> HRESULT;
    pub fn Close(&self) -> HRESULT;
    pub fn GetNumberOfItems(&self, count: *mut u32) -> HRESULT;
    pub fn GetProperty(&self, index: u32, prop: u32, value: *mut PropVariant) -> HRESULT;
    pub fn Extract(&self, indices: *const u32, count: u32, test: i32, callback: *mut c_void) -> HRESULT;
}

#[interface("23170F69-40C1-278A-0000-000600A00000")]
pub unsafe trait IOutArchive: IUnknown {
    pub fn UpdateItems(&self, stream: *mut c_void, count: u32, callback: *mut c_void) -> HRESULT;
}

pub type CreateObject = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
pub type GetNumberOfFormats = unsafe extern "system" fn(*mut u32) -> HRESULT;
pub type GetHandlerProperty2 = unsafe extern "system" fn(u32, u32, *mut PropVariant) -> HRESULT;

impl PropVariant {
    /// 7-Zip returns class IDs as a BSTR holding the 16 raw GUID bytes.
    pub fn as_guid(&self) -> Option<GUID> {
        if self.vt != VT_BSTR || self.value == 0 {
            return None;
        }
        let s = ManuallyDrop::new(unsafe { BSTR::from_raw(self.value as *const u16) });
        (s.len() == 8).then(|| unsafe { std::ptr::read_unaligned(s.as_ptr() as *const GUID) })
    }
}
