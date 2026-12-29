//! File types and Explorer menu for the installer build. The Store build declares these in its manifest.
//! Registered for the whole PC: Explorer on Windows 11 can ignore shell extensions registered for one user.
use std::path::Path;
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows_registry::{Key, Result, LOCAL_MACHINE};
use zipdori_common::{is_korean, ARCHIVE_EXTENSIONS, EXE_NAME, MENU_CLSID, MENU_DLL};

const PROG_ID: &str = "Zipdori.Archive";
const APP: &str = "Zipdori";
const MENU_KEYS: [&str; 2] = [r"Classes\*\shell\Zipdori", r"Classes\Directory\shell\Zipdori"];

fn clsid() -> String {
    format!("{{{:?}}}", windows_core::GUID::from_u128(MENU_CLSID))
}

pub fn register(dir: &Path) -> Result<()> {
    write(&LOCAL_MACHINE.create("Software")?, dir)?;
    notify();
    Ok(())
}

pub fn unregister() -> Result<()> {
    erase(&LOCAL_MACHINE.create("Software")?);
    notify();
    Ok(())
}

fn notify() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Only adds Zipdori as a choice. The user picks the default app in Windows settings.
fn write(root: &Key, dir: &Path) -> Result<()> {
    let exe = dir.join(EXE_NAME).display().to_string();
    let ko = is_korean();

    let server = root.create(format!(r"Classes\CLSID\{}\InprocServer32", clsid()))?;
    server.set_string("", dir.join(MENU_DLL).display().to_string())?;
    server.set_string("ThreadingModel", "Apartment")?;
    for key in MENU_KEYS {
        let k = root.create(key)?;
        k.set_string("ExplorerCommandHandler", clsid())?;
        // Without this Explorer hides the menu for more than 15 items.
        k.set_string("MultiSelectModel", "Player")?;
    }

    let prog = root.create(format!(r"Classes\{PROG_ID}"))?;
    prog.set_string("", if ko { "압축 파일" } else { "Archive" })?;
    prog.create("DefaultIcon")?.set_string("", format!("\"{exe}\",0"))?;
    prog.create(r"shell\open\command")?.set_string("", format!("\"{exe}\" open \"%1\""))?;

    let caps = root.create(r"Zipdori\Capabilities")?;
    caps.set_string("ApplicationName", if ko { "집도리" } else { APP })?;
    caps.set_string("ApplicationDescription", if ko { "간단한 압축 프로그램" } else { "Simple archive tool" })?;
    caps.set_string("ApplicationIcon", format!("\"{exe}\",0"))?;
    let types = caps.create("FileAssociations")?;
    for ext in ARCHIVE_EXTENSIONS {
        types.set_string(format!(".{ext}"), PROG_ID)?;
        root.create(format!(r"Classes\.{ext}\OpenWithProgids"))?.set_string(PROG_ID, "")?;
    }
    root.create("RegisteredApplications")?.set_string(APP, r"Software\Zipdori\Capabilities")
}

/// Removes only what `write` added. Missing keys are fine.
fn erase(root: &Key) {
    for key in MENU_KEYS {
        let _ = root.remove_tree(key);
    }
    let _ = root.remove_tree(format!(r"Classes\CLSID\{}", clsid()));
    let _ = root.remove_tree(format!(r"Classes\{PROG_ID}"));
    let _ = root.remove_tree("Zipdori");
    for ext in ARCHIVE_EXTENSIONS {
        if let Ok(k) = root.create(format!(r"Classes\.{ext}\OpenWithProgids")) {
            let _ = k.remove_value(PROG_ID);
        }
    }
    if let Ok(k) = root.create("RegisteredApplications") {
        let _ = k.remove_value(APP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_registry::CURRENT_USER;

    #[test]
    fn writes_and_erases_cleanly() {
        // A private key stands in for HKLM\Software.
        let name = format!(r"Software\zipdori-test-{}", std::process::id());
        let root = CURRENT_USER.create(&name).unwrap();
        root.create(r"Classes\.zip\OpenWithProgids").unwrap().set_string("Other.App", "").unwrap();
        write(&root, Path::new(r"C:\앱\집도리")).unwrap();
        let id = root.open(MENU_KEYS[0]).unwrap().get_string("ExplorerCommandHandler").unwrap();
        assert_eq!(id, "{6B1F3C52-8E0D-4C57-9A41-2D7C5E90B3A6}");
        let dll = root.open(format!(r"Classes\CLSID\{id}\InprocServer32")).unwrap().get_string("").unwrap();
        assert_eq!(dll, r"C:\앱\집도리\zipdori_menu.dll");

        erase(&root);
        assert!(root.open(MENU_KEYS[0]).is_err() && root.open("Zipdori").is_err());
        let others = root.open(r"Classes\.zip\OpenWithProgids").unwrap();
        assert!(others.get_string("Other.App").is_ok() && others.get_string(PROG_ID).is_err());
        CURRENT_USER.remove_tree(&name).unwrap();
    }
}
