use sevenzip::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn engine() -> Engine {
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/7zip/7z.dll");
    Engine::load(&dll.canonicalize().expect("run scripts/fetch-7zip.ps1 first")).unwrap()
}

fn sample(root: &Path) -> PathBuf {
    let dir = root.join("집도리 샘플");
    fs::create_dir_all(dir.join("하위/빈 폴더")).unwrap();
    fs::write(dir.join("안녕.txt"), "안녕하세요".repeat(1000)).unwrap();
    fs::write(dir.join("하위/data.bin"), (0..200_000u32).flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    fs::write(dir.join("빈 파일.txt"), "").unwrap();
    dir
}

fn options(format: Format, password: Option<&str>) -> CreateOptions {
    CreateOptions { format, level: Level::Normal, password: password.map(Into::into) }
}

#[test]
fn roundtrip_with_and_without_password() {
    let e = engine();
    for (format, name, secret) in [(Format::Zip, "a.zip", "pass 1!"), (Format::SevenZip, "a.7z", "비밀번호 1!")] {
        for password in [None, Some(secret)] {
            let tmp = tempfile::tempdir().unwrap();
            let src = sample(tmp.path());
            let made = e
                .create_archive(&tmp.path().join(name), std::slice::from_ref(&src), &options(format, password), Arc::default())
                .unwrap();

            let archive = e.open(&made, password).unwrap();
            assert_eq!(archive.entries().len(), 6);
            let progress = Arc::new(Progress::default());
            let report = archive.extract(&tmp.path().join("out"), None, progress.clone()).unwrap();
            assert!(report.errors.is_empty(), "{report:?}");
            assert_eq!(report.files, 3);
            assert!(progress.total() > 0 && progress.done() == progress.total());

            let out = tmp.path().join("out/집도리 샘플");
            assert!(out.join("하위/빈 폴더").is_dir());
            for f in ["안녕.txt", "하위/data.bin", "빈 파일.txt"] {
                assert_eq!(fs::read(src.join(f)).unwrap(), fs::read(out.join(f)).unwrap(), "{f}");
                let m = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
                let diff = m(&src.join(f)).duration_since(m(&out.join(f))).unwrap_or_default();
                assert!(diff.as_secs() <= 2, "{f} modified time");
            }
        }
    }
}

#[test]
fn password_errors_are_distinct() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = sample(tmp.path());

    let seven = e.create_archive(&tmp.path().join("s.7z"), std::slice::from_ref(&src), &options(Format::SevenZip, Some("a")), Arc::default()).unwrap();
    assert!(matches!(e.open(&seven, None), Err(Error::PasswordRequired)));
    assert!(matches!(e.open(&seven, Some("b")), Err(Error::WrongPassword)));

    let zip = e.create_archive(&tmp.path().join("s.zip"), &[src], &options(Format::Zip, Some("a")), Arc::default()).unwrap();
    let korean = e.create_archive(&tmp.path().join("k.zip"), &[tmp.path().join("s.7z")], &options(Format::Zip, Some("비밀")), Arc::default());
    assert!(matches!(korean, Err(Error::PasswordNotAscii)));
    let out = tmp.path().join("out");
    assert!(matches!(e.open(&zip, None).unwrap().extract(&out, None, Arc::default()), Err(Error::PasswordRequired)));
    let report = e.open(&zip, Some("b")).unwrap().extract(&out, None, Arc::default()).unwrap();
    assert!(report.errors.iter().any(|(_, k)| *k == ItemError::WrongPassword), "{report:?}");
    assert!(!out.join("집도리 샘플/안녕.txt").exists(), "failed files must not be left behind");
}

#[test]
fn never_overwrites_and_extracts_selection() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = sample(tmp.path());
    let zip = e.create_archive(&tmp.path().join("a.zip"), std::slice::from_ref(&src), &options(Format::Zip, None), Arc::default()).unwrap();
    let second = e.create_archive(&tmp.path().join("a.zip"), &[src], &options(Format::Zip, None), Arc::default()).unwrap();
    assert_eq!(second.file_name().unwrap(), "a (2).zip");

    let archive = e.open(&zip, None).unwrap();
    let hello = archive.entries().iter().find(|x| x.path.ends_with("안녕.txt")).unwrap().index;
    let out = tmp.path().join("out");
    for _ in 0..2 {
        assert_eq!(archive.extract(&out, Some(&[hello]), Arc::default()).unwrap().files, 1);
    }
    let names: Vec<_> = fs::read_dir(out.join("집도리 샘플")).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn cancel_removes_partial_output() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = sample(tmp.path());
    let progress = Arc::new(Progress::default());
    progress.cancel();
    let target = tmp.path().join("a.zip");
    assert!(matches!(e.create_archive(&target, &[src], &options(Format::Zip, None), progress), Err(Error::Cancelled)));
    assert!(!target.exists());
}

#[test]
fn rejects_non_archives() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("fake.zip");
    fs::write(&f, "not an archive").unwrap();
    assert!(matches!(engine().open(&f, None), Err(Error::Unsupported)));
    assert!(matches!(engine().open(&tmp.path().join("none.zip"), None), Err(Error::Io(_))));
}

/// Hand-built stored ZIP whose entry points outside the destination.
#[test]
fn blocks_path_traversal() {
    let name = b"../evil.txt";
    let (n, zero) = ((name.len() as u16).to_le_bytes(), [0u8; 12]);
    let mut z = b"PK\x03\x04\x14\0\0\0\0\0\0\0\x21\0".to_vec();
    z.extend(zero);
    z.extend(n);
    z.extend([0, 0]);
    z.extend(name);
    let cd = z.len() as u32;
    z.extend(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\x21\0");
    z.extend(zero);
    z.extend(n);
    z.extend([0u8; 16]);
    z.extend(name);
    let size = z.len() as u32 - cd;
    z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    z.extend(size.to_le_bytes());
    z.extend(cd.to_le_bytes());
    z.extend([0, 0]);

    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("evil.zip");
    fs::write(&f, z).unwrap();
    let report = engine().open(&f, None).unwrap().extract(&tmp.path().join("out"), None, Arc::default()).unwrap();
    assert_eq!(report.files, 0);
    assert_eq!(report.errors[0].1, ItemError::UnsafePath);
    assert!(!tmp.path().join("evil.txt").exists());
}
