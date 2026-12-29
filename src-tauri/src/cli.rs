//! Command line used by Explorer, file associations and the installer.
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    Home,
    Open(PathBuf),
    ExtractHere(Vec<PathBuf>),
    ExtractFolder(Vec<PathBuf>),
    ExtractTo(Vec<PathBuf>),
    Compress(Vec<PathBuf>),
    CompressOptions(Vec<PathBuf>),
    Register,
    Unregister,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Launch {
    let mut args = args.peekable();
    let Some(first) = args.next() else { return Launch::Home };
    let verb = first.to_string_lossy().into_owned();
    let paths = |args: &mut dyn Iterator<Item = OsString>| -> Vec<PathBuf> {
        let rest: Vec<OsString> = args.collect();
        match rest.as_slice() {
            [flag, file] if flag == "--list" => read_list(file.into()),
            _ => rest.into_iter().map(PathBuf::from).collect(),
        }
    };
    let (make, list): (fn(Vec<PathBuf>) -> Launch, _) = match verb.as_str() {
        "register" => return Launch::Register,
        "unregister" => return Launch::Unregister,
        "open" => return paths(&mut args).into_iter().next().map_or(Launch::Home, Launch::Open),
        "extract-here" => (Launch::ExtractHere, paths(&mut args)),
        "extract-folder" => (Launch::ExtractFolder, paths(&mut args)),
        "extract-to" => (Launch::ExtractTo, paths(&mut args)),
        "compress" => (Launch::Compress, paths(&mut args)),
        "compress-options" => (Launch::CompressOptions, paths(&mut args)),
        // A bare path comes from "Open with" or a file dropped on the icon.
        _ => return Launch::Open(first.into()),
    };
    if list.is_empty() { Launch::Home } else { make(list) }
}

fn read_list(file: PathBuf) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    // Only delete what the Explorer menu wrote.
    if file.file_name().is_some_and(|n| n.to_string_lossy().starts_with("zipdori-list-")) {
        let _ = std::fs::remove_file(&file);
    }
    text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Launch {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn parses_verbs_and_bare_paths() {
        assert_eq!(run(&[]), Launch::Home);
        assert_eq!(run(&["C:\\가 나.zip"]), Launch::Open("C:\\가 나.zip".into()));
        assert_eq!(run(&["open", "a.zip"]), Launch::Open("a.zip".into()));
        assert_eq!(run(&["extract-here"]), Launch::Home);
        assert_eq!(run(&["compress", "a", "b"]), Launch::Compress(vec!["a".into(), "b".into()]));
    }

    #[test]
    fn reads_and_deletes_list() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("zipdori-list-1.txt");
        std::fs::write(&list, "C:\\하나.zip\nC:\\둘.zip").unwrap();
        let got = run(&["extract-here", "--list", list.to_str().unwrap()]);
        assert_eq!(got, Launch::ExtractHere(vec!["C:\\하나.zip".into(), "C:\\둘.zip".into()]));
        assert!(!list.exists());
    }
}
