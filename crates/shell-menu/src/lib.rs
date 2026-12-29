//! Explorer context menu. Runs inside explorer.exe or a surrogate, so it only starts the app and never panics.
#![allow(non_snake_case)]

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_NOTIMPL, E_POINTER, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    SHStrDupW, ECF_DEFAULT, ECF_HASSUBCOMMANDS, ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH,
};
use windows_core::{implement, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PWSTR};
use zipdori_common::{archive_stem, is_archive, is_korean, EXE_NAME, MENU_CLSID};

static LIVE_OBJECTS: AtomicU32 = AtomicU32::new(0);

/// Keeps the DLL loaded while any object exists.
struct Alive;
impl Alive {
    fn new() -> Self {
        LIVE_OBJECTS.fetch_add(1, Ordering::Relaxed);
        Alive
    }
}
impl Drop for Alive {
    fn drop(&mut self) {
        LIVE_OBJECTS.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Root,
    ExtractHere,
    ExtractFolder,
    ExtractTo,
    Open,
    CompressZip,
    CompressOptions,
}

const CHILDREN: [Item; 6] =
    [Item::ExtractHere, Item::ExtractFolder, Item::ExtractTo, Item::Open, Item::CompressZip, Item::CompressOptions];

impl Item {
    fn title(self, paths: &[PathBuf]) -> String {
        let ko = is_korean();
        let t = match (self, ko) {
            (Item::Root, true) => "집도리",
            (Item::Root, false) => "Zipdori",
            (Item::ExtractHere, true) => "여기에 풀기",
            (Item::ExtractHere, false) => "Extract here",
            (Item::ExtractFolder, true) => "폴더 만들어 풀기",
            (Item::ExtractFolder, false) => "Extract to new folder",
            (Item::ExtractTo, true) => "위치 골라 풀기...",
            (Item::ExtractTo, false) => "Extract to...",
            (Item::Open, true) => "열어보기",
            (Item::Open, false) => "Open",
            (Item::CompressOptions, true) => "옵션 정해서 압축...",
            (Item::CompressOptions, false) => "Compress with options...",
            (Item::CompressZip, _) => {
                let mut name = archive_stem(paths);
                if name.chars().count() > 40 {
                    name = name.chars().take(39).chain(['…']).collect();
                }
                return if ko { format!("\"{name}.zip\"으로 압축") } else { format!("Compress to \"{name}.zip\"") };
            }
        };
        t.to_owned()
    }

    fn verb(self) -> &'static str {
        match self {
            Item::Root => "",
            Item::ExtractHere => "extract-here",
            Item::ExtractFolder => "extract-folder",
            Item::ExtractTo => "extract-to",
            Item::Open => "open",
            Item::CompressZip => "compress",
            Item::CompressOptions => "compress-options",
        }
    }

    fn is_visible(self, paths: &[PathBuf]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let archives = paths.iter().all(|p| is_archive(p) && !p.is_dir());
        match self {
            Item::Root => true,
            Item::Open => archives && paths.len() == 1,
            Item::ExtractHere | Item::ExtractFolder | Item::ExtractTo => archives,
            Item::CompressZip | Item::CompressOptions => !archives,
        }
    }
}

fn selected(items: Ref<IShellItemArray>) -> Vec<PathBuf> {
    let Some(items) = items.as_ref() else { return Vec::new() };
    unsafe {
        let count = items.GetCount().unwrap_or(0);
        (0..count)
            .filter_map(|i| {
                let name = items.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let path = PathBuf::from(OsString::from_wide(name.as_wide()));
                CoTaskMemFree(Some(name.0 as *const c_void));
                Some(path)
            })
            .collect()
    }
}

fn app_path() -> Option<PathBuf> {
    let mut module = HMODULE::default();
    let mut buf = vec![0u16; 32768];
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            windows_core::PCWSTR(app_path as *const u16),
            &mut module,
        )
        .ok()?;
        let len = GetModuleFileNameW(Some(module), &mut buf) as usize;
        (len > 0).then(|| PathBuf::from(OsString::from_wide(&buf[..len])).with_file_name(EXE_NAME))
    }
}

/// The selection goes through a file, because command lines are limited to 32,767 characters.
fn write_list(paths: &[PathBuf]) -> std::io::Result<PathBuf> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("zipdori-list-{}-{nanos}-{n}.txt", std::process::id()));
    let text: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
    std::fs::write(&file, text.join("\n"))?;
    Ok(file)
}

fn launch(exe: &Path, item: Item, paths: &[PathBuf]) -> std::io::Result<()> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let list = write_list(paths)?;
    Command::new(exe).arg(item.verb()).arg("--list").arg(list).creation_flags(CREATE_NO_WINDOW).spawn()?;
    Ok(())
}

#[implement(IExplorerCommand)]
struct MenuCommand {
    item: Item,
    _alive: Alive,
}

impl MenuCommand {
    fn create(item: Item) -> IExplorerCommand {
        Self { item, _alive: Alive::new() }.into()
    }
}

impl IExplorerCommand_Impl for MenuCommand_Impl {
    fn GetTitle(&self, items: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { SHStrDupW(&HSTRING::from(self.item.title(&selected(items)))) }
    }
    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        match (self.item, app_path()) {
            (Item::Root, Some(exe)) => unsafe { SHStrDupW(&HSTRING::from(format!("{},0", exe.display()))) },
            _ => Err(E_NOTIMPL.into()),
        }
    }
    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(GUID::from_u128(MENU_CLSID + self.item as u128))
    }
    fn GetState(&self, items: Ref<IShellItemArray>, _: BOOL) -> Result<u32> {
        Ok(if self.item.is_visible(&selected(items)) { ECS_ENABLED.0 } else { ECS_HIDDEN.0 } as u32)
    }
    fn Invoke(&self, items: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let paths = selected(items);
        if self.item == Item::Root || paths.is_empty() {
            return Ok(());
        }
        let exe = app_path().ok_or(E_FAIL)?;
        launch(&exe, self.item, &paths).map_err(|_| E_FAIL.into())
    }
    fn GetFlags(&self) -> Result<u32> {
        Ok(if self.item == Item::Root { ECF_HASSUBCOMMANDS.0 } else { ECF_DEFAULT.0 } as u32)
    }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        if self.item != Item::Root {
            return Err(E_NOTIMPL.into());
        }
        Ok(CommandList { next: AtomicU32::new(0), _alive: Alive::new() }.into())
    }
}

#[implement(IEnumExplorerCommand)]
struct CommandList {
    next: AtomicU32,
    _alive: Alive,
}

impl IEnumExplorerCommand_Impl for CommandList_Impl {
    fn Next(&self, count: u32, out: *mut Option<IExplorerCommand>, fetched: *mut u32) -> HRESULT {
        if out.is_null() {
            return E_POINTER;
        }
        let mut n = 0;
        while n < count {
            let Some(item) = CHILDREN.get(self.next.load(Ordering::Relaxed) as usize) else { break };
            self.next.fetch_add(1, Ordering::Relaxed);
            unsafe { out.add(n as usize).write(Some(MenuCommand::create(*item))) };
            n += 1;
        }
        if !fetched.is_null() {
            unsafe { *fetched = n };
        }
        if n == count { S_OK } else { S_FALSE }
    }
    fn Skip(&self, count: u32) -> Result<()> {
        self.next.fetch_add(count, Ordering::Relaxed);
        Ok(())
    }
    fn Reset(&self) -> Result<()> {
        self.next.store(0, Ordering::Relaxed);
        Ok(())
    }
    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        Ok(CommandList { next: AtomicU32::new(self.next.load(Ordering::Relaxed)), _alive: Alive::new() }.into())
    }
}

#[implement(IClassFactory)]
struct Factory {
    _alive: Alive,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<windows_core::IUnknown>, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if out.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *out = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { MenuCommand::create(Item::Root).query(iid, out).ok() }
    }
    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LIVE_OBJECTS.fetch_add(1, Ordering::Relaxed);
        } else {
            LIVE_OBJECTS.fetch_sub(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

/// # Safety
/// Called by COM with valid pointers.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = std::ptr::null_mut();
    if *clsid != GUID::from_u128(MENU_CLSID) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory { _alive: Alive::new() }.into();
    factory.query(iid, out)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE_OBJECTS.load(Ordering::Relaxed) == 0 { S_OK } else { S_FALSE }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{ILCreateFromPathW, SHCreateShellItemArrayFromIDLists};

    fn shell_items(paths: &[PathBuf]) -> IShellItemArray {
        unsafe {
            let ids: Vec<_> = paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path())) as *const _).collect();
            SHCreateShellItemArrayFromIDLists(&ids).unwrap()
        }
    }

    /// Walks the menu exactly like Explorer: class factory, root, sub commands, state, title.
    fn visible_titles(paths: &[PathBuf]) -> Vec<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let items = shell_items(paths);
            let mut raw = std::ptr::null_mut();
            DllGetClassObject(&GUID::from_u128(MENU_CLSID), &IClassFactory::IID, &mut raw).unwrap();
            let factory = IClassFactory::from_raw(raw);
            let root: IExplorerCommand = factory.CreateInstance(None).unwrap();
            assert_eq!(root.GetFlags().unwrap(), ECF_HASSUBCOMMANDS.0 as u32);
            let list = root.EnumSubCommands().unwrap();
            let mut titles = Vec::new();
            loop {
                let mut one = [None];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)) != S_OK {
                    break;
                }
                let c = one[0].take().unwrap();
                if c.GetState(&items, true).unwrap() == ECS_ENABLED.0 as u32 {
                    titles.push(c.GetTitle(&items).unwrap().to_string().unwrap());
                }
            }
            titles
        }
    }

    #[test]
    fn menu_matches_selection() {
        let tmp = tempfile::tempdir().unwrap();
        let make = |n: &str| {
            let p = tmp.path().join(n);
            std::fs::write(&p, "").unwrap();
            p
        };
        let (zip, rar, txt) = (make("a.zip"), make("b.rar"), make("문서.txt"));
        assert_eq!(visible_titles(std::slice::from_ref(&zip)).len(), 4);
        assert_eq!(visible_titles(&[zip.clone(), rar]).len(), 3);
        let one = visible_titles(std::slice::from_ref(&txt));
        assert_eq!(one.len(), 2);
        assert!(one[0].contains("문서.zip"), "{one:?}");
        assert_eq!(visible_titles(&[zip, txt]).len(), 2);
        assert_eq!(DllCanUnloadNow(), S_OK);
    }
}
