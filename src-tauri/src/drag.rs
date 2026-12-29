//! Drags archive items into Explorer. Files are extracted only once the mouse button is released.
#![allow(non_snake_case)]
use crate::job::Job;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HGLOBAL, POINT, S_OK,
};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{SHCreateDataObject, DROPFILES};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
use windows_core::{implement, BOOL, HRESULT};

type Extract = Box<dyn FnOnce() -> Arc<Job>>;

#[implement(IDropSource)]
struct Source {
    extract: RefCell<Option<Extract>>,
}

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.contains(MK_LBUTTON) {
            return S_OK;
        }
        let Some(extract) = self.extract.borrow_mut().take() else { return DRAGDROP_S_CANCEL };
        let job = extract();
        // This is the UI thread, so keep the window alive while the worker extracts.
        while !job.wait(Duration::from_millis(10)) {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        if job.succeeded() { DRAGDROP_S_DROP } else { DRAGDROP_S_CANCEL }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// CF_HDROP block: header, then NUL-terminated paths, then a final NUL.
fn hdrop(paths: &[PathBuf]) -> windows_core::Result<HGLOBAL> {
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.to_string_lossy().encode_utf16());
        wide.push(0);
    }
    wide.push(0);
    let header = std::mem::size_of::<DROPFILES>();
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, header + wide.len() * 2)?;
        let ptr = GlobalLock(mem) as *mut u8;
        let info = DROPFILES { pFiles: header as u32, pt: POINT::default(), fNC: false.into(), fWide: true.into() };
        ptr.cast::<DROPFILES>().write_unaligned(info);
        std::ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), ptr.add(header), wide.len() * 2);
        let _ = GlobalUnlock(mem);
        Ok(mem)
    }
}

fn data_object(paths: &[PathBuf]) -> windows_core::Result<IDataObject> {
    unsafe {
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        let medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: hdrop(paths)? },
            pUnkForRelease: Default::default(),
        };
        // The data object owns the memory from here.
        data.SetData(&format, &medium, true)?;
        Ok(data)
    }
}

/// Must run on the UI thread while the left button is down. `paths` are where `extract` will put the files.
pub fn start(paths: &[PathBuf], extract: Extract) -> windows_core::Result<bool> {
    let data = data_object(paths)?;
    let source: IDropSource = Source { extract: RefCell::new(Some(extract)) }.into();
    let mut effect = DROPEFFECT::default();
    let hr = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE, &mut effect) };
    hr.ok()?;
    Ok(hr == DRAGDROP_S_DROP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    #[test]
    fn explorer_can_read_the_paths() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let paths = [PathBuf::from(r"C:\임시\한글.txt"), PathBuf::from(r"C:\임시\b")];
            let data = data_object(&paths).unwrap();
            let format = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let medium = data.GetData(&format).unwrap();
            let drop = HDROP(medium.u.hGlobal.0);
            assert_eq!(DragQueryFileW(drop, u32::MAX, None), 2);
            let mut buf = [0u16; 260];
            let n = DragQueryFileW(drop, 0, Some(&mut buf)) as usize;
            assert_eq!(String::from_utf16_lossy(&buf[..n]), r"C:\임시\한글.txt");
        }
    }
}
