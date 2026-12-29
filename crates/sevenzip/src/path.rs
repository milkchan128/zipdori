//! Turns untrusted archive paths into safe Windows paths.
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Returns a relative path that cannot leave the destination, or `None` when the name is hostile or empty.
pub fn sanitize(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in raw.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        out.push(sanitize_name(part));
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn sanitize_name(name: &str) -> String {
    // ':' would otherwise select a drive or an alternate data stream.
    let mut s: String = name
        .chars()
        .map(|c| if c < ' ' || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    // Windows silently drops trailing dots and spaces, which can turn ".. " into "..".
    let kept = s.trim_end_matches(['.', ' ']).len();
    let trailing = s[kept..].chars().count();
    s.truncate(kept);
    s.extend(std::iter::repeat_n('_', trailing));

    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = |p: &str| {
        stem.strip_prefix(p).is_some_and(|n| {
            let mut c = n.chars();
            matches!((c.next(), c.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
        })
    };
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT") {
        s.insert(0, '_');
    }
    s
}

/// Splits "a.tar.gz" into ("a", ".tar.gz") and "b.txt" into ("b", ".txt").
pub fn split_name(path: &Path) -> (String, String) {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let cut = match stem.to_ascii_lowercase().strip_suffix(".tar") {
        Some(base) if !base.is_empty() => base.len(),
        _ => stem.len(),
    };
    (name[..cut].to_owned(), name[cut..].to_owned())
}

/// Creates a folder that did not exist before: "a" becomes "a (2)" when taken.
pub fn create_unique_dir(path: &Path) -> io::Result<PathBuf> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut candidate = path.to_path_buf();
    let mut n = 2;
    loop {
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                candidate = path.with_file_name(format!("{name} ({n})"));
                n += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Creates a file without ever overwriting: "a.txt" becomes "a (2).txt" when taken.
pub fn create_unique(path: &Path) -> io::Result<(File, PathBuf)> {
    let (stem, ext) = split_name(path);
    let mut candidate = path.to_path_buf();
    let mut n = 2;
    loop {
        match OpenOptions::new().read(true).write(true).create_new(true).open(&candidate) {
            Ok(f) => return Ok((f, candidate)),
            // Opening over an existing directory reports PermissionDenied.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists || candidate.is_dir() => {
                candidate = path.with_file_name(format!("{stem} ({n}){ext}"));
                n += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_normal_paths() {
        assert_eq!(sanitize("한글/문서.txt"), Some(PathBuf::from("한글\\문서.txt")));
        assert_eq!(sanitize("./a//b"), Some(PathBuf::from("a\\b")));
    }

    #[test]
    fn never_escapes_destination() {
        for bad in ["../a", "a/../../b", "..\\a", "..", "", "/"] {
            assert_eq!(sanitize(bad), None, "{bad}");
        }
        for odd in ["C:\\Windows\\x", "\\\\server\\share\\x", "/etc/x", ".. /x", "a:stream"] {
            let p = sanitize(odd).unwrap();
            assert!(p.components().all(|c| matches!(c, std::path::Component::Normal(_))), "{odd} -> {p:?}");
            assert!(!p.to_string_lossy().contains(':'));
        }
    }

    #[test]
    fn splits_double_extensions() {
        let split = |n: &str| split_name(Path::new(n));
        assert_eq!(split("C:\\x\\한글.tar.gz"), ("한글".into(), ".tar.gz".into()));
        assert_eq!(split("a.b.zip"), ("a.b".into(), ".zip".into()));
        assert_eq!(split(".tar"), (".tar".into(), "".into()));
    }

    #[test]
    fn renames_reserved_devices() {
        assert_eq!(sanitize("NUL.txt"), Some(PathBuf::from("_NUL.txt")));
        assert_eq!(sanitize("com1"), Some(PathBuf::from("_com1")));
        assert_eq!(sanitize("console.log"), Some(PathBuf::from("console.log")));
    }
}
