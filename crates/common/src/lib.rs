//! Facts shared by the app and the Explorer menu.
use std::path::Path;

pub const EXE_NAME: &str = "zipdori.exe";
pub const MENU_DLL: &str = "zipdori_menu.dll";
/// Class ID of the Explorer menu. Also written in packaging/AppxManifest.xml.
pub const MENU_CLSID: u128 = 0x6B1F3C52_8E0D_4C57_9A41_2D7C5E90B3A6;

/// File types registered with Windows and treated as archives in the UI.
pub const ARCHIVE_EXTENSIONS: [&str; 27] = [
    "zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz", "tbz2", "xz", "txz", "zst", "tzst", "lzma", "tlz", "z",
    "taz", "iso", "cab", "arj", "lzh", "lha", "wim", "cpio", "rpm", "deb", "001",
];

pub fn is_archive(path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    ARCHIVE_EXTENSIONS.contains(&ext.as_str())
}

/// Korean display language or Korean region: many people in Korea run Windows in English.
pub fn is_korean() -> bool {
    use windows::Win32::Globalization::{GetUserDefaultLangID, GetUserDefaultUILanguage};
    const LANG_KOREAN: u16 = 0x12;
    unsafe { [GetUserDefaultUILanguage(), GetUserDefaultLangID()].iter().any(|l| l & 0x3FF == LANG_KOREAN) }
}

/// Base name for a new archive: the item itself, or the parent folder for several items.
pub fn archive_stem(inputs: &[impl AsRef<Path>]) -> String {
    let name = match inputs {
        [one] => {
            let p = one.as_ref();
            if p.is_dir() { p.file_name() } else { p.file_stem() }
        }
        [first, ..] => first.as_ref().parent().and_then(Path::file_name),
        [] => None,
    };
    name.map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| if is_korean() { "압축" } else { "Archive" }.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems() {
        assert_eq!(archive_stem(&["C:\\문서\\보고서.v2.txt"]), "보고서.v2");
        assert_eq!(archive_stem(&["C:\\문서\\a.txt", "C:\\문서\\b.txt"]), "문서");
        assert!(is_archive(Path::new("A.ZIP")) && !is_archive(Path::new("a.docx")));
    }
}
