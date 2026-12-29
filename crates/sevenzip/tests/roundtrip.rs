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

fn with(password: Option<&str>) -> OpenOptions {
    OpenOptions { password: password.map(Into::into), ..Default::default() }
}

fn all() -> ExtractOptions {
    ExtractOptions::default()
}

fn options(format: Format, password: Option<&str>) -> CreateOptions {
    CreateOptions { format, level: Level::Normal, password: password.map(Into::into) }
}

#[test]
fn roundtrip_with_and_without_password() {
    let e = engine();
    for (format, name, secret) in [(Format::Zip, "a.zip", "pass 1!"), (Format::SevenZip, "a.7z", "비밀번호 1!"), (Format::TarGz, "a.tar.gz", "")] {
        for password in [None, Some(secret)].into_iter().filter(|p| *p != Some("")) {
            let tmp = tempfile::tempdir().unwrap();
            let src = sample(tmp.path());
            let made = e
                .create_archive(&tmp.path().join(name), std::slice::from_ref(&src), &options(format, password), Arc::default())
                .unwrap();

            let archive = e.open(&made, &with(password)).unwrap();
            assert_eq!(archive.entries().len(), 6);
            let progress = Arc::new(Progress::default());
            let report = archive.extract(&tmp.path().join("out"), &all(), progress.clone()).unwrap();
            assert!(report.errors.is_empty(), "{report:?}");
            assert_eq!(report.files, 3);
            assert!(progress.fraction() == 1.0);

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
    assert!(matches!(e.open(&seven, &with(None)), Err(Error::PasswordRequired)));
    assert!(matches!(e.open(&seven, &with(Some("b"))), Err(Error::WrongPassword)));

    let zip = e.create_archive(&tmp.path().join("s.zip"), &[src], &options(Format::Zip, Some("a")), Arc::default()).unwrap();
    let korean = e.create_archive(&tmp.path().join("k.zip"), &[tmp.path().join("s.7z")], &options(Format::Zip, Some("비밀")), Arc::default());
    assert!(matches!(korean, Err(Error::PasswordNotAscii)));
    let out = tmp.path().join("out");
    assert!(matches!(e.open(&zip, &with(None)).unwrap().extract(&out, &all(), Arc::default()), Err(Error::PasswordRequired)));
    assert!(e.open(&zip, &with(None)).unwrap().needs_password());
    assert!(!e.open(&zip, &with(Some("b"))).unwrap().check_password(Arc::default()).unwrap());
    assert!(e.open(&zip, &with(Some("a"))).unwrap().check_password(Arc::default()).unwrap());
    let report = e.open(&zip, &with(Some("b"))).unwrap().extract(&out, &all(), Arc::default()).unwrap();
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

    let archive = e.open(&zip, &with(None)).unwrap();
    let hello = archive.entries().iter().find(|x| x.path.ends_with("안녕.txt")).unwrap().index;
    let out = tmp.path().join("out");
    for _ in 0..2 {
        assert_eq!(archive.extract(&out, &ExtractOptions { indices: Some(vec![hello]), ..all() }, Arc::default()).unwrap().files, 1);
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
    assert!(matches!(engine().open(&f, &with(None)), Err(Error::Unsupported)));
    assert!(matches!(engine().open(&tmp.path().join("none.zip"), &with(None)), Err(Error::Io(_))));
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
    let report = engine().open(&f, &with(None)).unwrap().extract(&tmp.path().join("out"), &all(), Arc::default()).unwrap();
    assert_eq!(report.files, 0);
    assert_eq!(report.errors[0].1, ItemError::UnsafePath);
    assert!(!tmp.path().join("evil.txt").exists());
}

fn le16(v: usize) -> [u8; 2] {
    (v as u16).to_le_bytes()
}

/// Stored ZIP of empty files with raw name bytes and no UTF-8 flag.
fn raw_zip(names: &[&[u8]]) -> Vec<u8> {
    let (mut body, mut central) = (Vec::new(), Vec::new());
    for name in names {
        let offset = body.len() as u32;
        body.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\x21\0");
        body.extend([0u8; 12]);
        body.extend(le16(name.len()));
        body.extend([0, 0]);
        body.extend(*name);
        central.extend(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\x21\0");
        central.extend([0u8; 12]);
        central.extend(le16(name.len()));
        central.extend([0u8; 12]);
        central.extend(offset.to_le_bytes());
        central.extend(*name);
    }
    let start = body.len() as u32;
    let size = central.len() as u32;
    body.extend(central);
    body.extend(b"PK\x05\x06\0\0\0\0");
    body.extend(le16(names.len()));
    body.extend(le16(names.len()));
    body.extend(size.to_le_bytes());
    body.extend(start.to_le_bytes());
    body.extend([0, 0]);
    body
}

#[test]
fn detects_old_zip_names_and_allows_override() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("old.zip");
    let names = |cp| {
        let a = engine().open(&f, &OpenOptions { code_page: cp, ..Default::default() }).unwrap();
        a.entries().iter().map(|e| e.path.clone()).collect::<Vec<_>>()
    };
    fs::write(&f, raw_zip(&[b"\xC7\xD1\xB1\xDB.txt", b"plain.txt"])).unwrap();
    assert_eq!(names(None), ["한글.txt", "plain.txt"]);
    assert_ne!(names(Some(932))[0], "한글.txt");
    fs::write(&f, raw_zip(&[b"\x82\xB1\x82\xF1\x82\xC9\x82\xBF\x82\xCD.txt"])).unwrap();
    assert_eq!(names(None), ["こんにちは.txt"]);
}

#[test]
fn conflicts_follow_the_decision() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("a.txt");
    fs::write(&src, "new").unwrap();
    let zip = e.create_archive(&tmp.path().join("a.zip"), &[src], &options(Format::Zip, None), Arc::default()).unwrap();
    let archive = e.open(&zip, &with(None)).unwrap();

    let run = |d: Decision| {
        let out = tmp.path().join(format!("{d:?}"));
        fs::create_dir(&out).unwrap();
        fs::write(out.join("a.txt"), "old!").unwrap();
        let mut p = fs::metadata(out.join("a.txt")).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(out.join("a.txt"), p).unwrap();
        let o = ExtractOptions {
            on_conflict: Some(Arc::new(move |c: &Conflict| {
                assert_eq!((c.old_size, c.new_size), (4, 3));
                d
            })),
            ..all()
        };
        let result = archive.extract(&out, &o, Arc::default());
        let count = fs::read_dir(&out).unwrap().count();
        (result, fs::read_to_string(out.join("a.txt")).unwrap(), count)
    };
    let (r, text, count) = run(Decision::Overwrite);
    assert_eq!((r.unwrap().files, text.as_str(), count), (1, "new", 1));
    let (r, text, count) = run(Decision::Skip);
    assert_eq!((r.unwrap().skipped, text.as_str(), count), (1, "old!", 1));
    let (r, text, count) = run(Decision::KeepBoth);
    assert_eq!((r.unwrap().files, text.as_str(), count), (1, "old!", 2));
    let (r, text, count) = run(Decision::Cancel);
    assert!(matches!(r, Err(Error::Cancelled)));
    assert_eq!((text.as_str(), count), ("old!", 1));
}

#[test]
fn copies_zone_and_strips_folders() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = sample(tmp.path());
    let zip = e.create_archive(&tmp.path().join("a.zip"), &[src], &options(Format::Zip, None), Arc::default()).unwrap();
    let archive = e.open(&zip, &with(None)).unwrap();
    assert!(archive.has_single_root());
    let zone = b"[ZoneTransfer]\r\nZoneId=3\r\n".to_vec();
    let o = ExtractOptions { strip: 1, zone: Some(zone.clone()), ..all() };
    let out = tmp.path().join("out");
    archive.extract(&out, &o, Arc::default()).unwrap();
    let hello = out.join("안녕.txt");
    assert_eq!(fs::read(format!("{}:Zone.Identifier", hello.display())).unwrap(), zone);
    let age = fs::metadata(&hello).unwrap().modified().unwrap().elapsed().unwrap_or_default();
    assert!(age.as_secs() < 3600);
}

#[test]
fn opens_split_archives() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let src = sample(tmp.path());
    for (format, name) in [(Format::SevenZip, "a.7z"), (Format::TarGz, "b.tar.gz")] {
        let made = e.create_archive(&tmp.path().join(name), std::slice::from_ref(&src), &options(format, None), Arc::default()).unwrap();
        let data = fs::read(made).unwrap();
        let (first, second) = data.split_at(data.len() / 2);
        fs::write(tmp.path().join(format!("{name}.001")), first).unwrap();
        fs::write(tmp.path().join(format!("{name}.002")), second).unwrap();
        let a = e.open(&tmp.path().join(format!("{name}.001")), &with(None)).unwrap();
        assert_eq!(a.entries().len(), 6, "{name}");
        let out = tmp.path().join(format!("out-{name}"));
        let r = a.extract(&out, &all(), Arc::default()).unwrap();
        assert_eq!((r.files, r.errors.len()), (3, 0));
    }
}

#[test]
fn same_names_from_different_folders_stay_separate() {
    let e = engine();
    let tmp = tempfile::tempdir().unwrap();
    let inputs: Vec<_> = ["x", "y"]
        .iter()
        .map(|d| {
            fs::create_dir(tmp.path().join(d)).unwrap();
            let f = tmp.path().join(d).join("a.txt");
            fs::write(&f, d).unwrap();
            f
        })
        .collect();
    let zip = e.create_archive(&tmp.path().join("a.zip"), &inputs, &options(Format::Zip, None), Arc::default()).unwrap();
    let a = e.open(&zip, &with(None)).unwrap();
    let names: Vec<_> = a.entries().iter().map(|x| x.path.as_str()).collect();
    assert_eq!(names, ["a.txt", "a (2).txt"]);
    assert!(!a.has_single_root());
}

/// Stored RAR5 archive built by hand, because 7-Zip cannot create RAR.
#[test]
fn extracts_rar5() {
    fn crc32(data: &[u8]) -> u32 {
        !data.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }))
    }
    fn block(body: &[u8]) -> Vec<u8> {
        let mut sized = vec![body.len() as u8];
        sized.extend(body);
        let mut out = crc32(&sized).to_le_bytes().to_vec();
        out.extend(sized);
        out
    }
    let (name, data) = ("집.txt", b"rar works");
    let mut file = vec![2, 2, data.len() as u8, 4, data.len() as u8, 0x20];
    file.extend(crc32(data).to_le_bytes());
    file.extend([0, 0, name.len() as u8]);
    file.extend(name.as_bytes());
    let mut rar = b"Rar!\x1a\x07\x01\0".to_vec();
    rar.extend(block(&[1, 0, 0]));
    rar.extend(block(&file));
    rar.extend(data);
    rar.extend(block(&[5, 0, 0]));

    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("a.rar");
    fs::write(&f, rar).unwrap();
    let r = engine().open(&f, &with(None)).unwrap().extract(tmp.path(), &all(), Arc::default()).unwrap();
    assert!(r.errors.is_empty(), "{r:?}");
    assert_eq!(fs::read(tmp.path().join(name)).unwrap(), data);
}
