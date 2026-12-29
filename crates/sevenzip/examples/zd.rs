//! Engine check without a UI: `zd x <archive> <dest>` or `zd a <archive.zip|.7z> <password|-> <input>`.
use sevenzip::*;
use std::{path::Path, sync::Arc, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/7zip/7z.dll").canonicalize().unwrap();
    let start = Instant::now();
    let e = Engine::load(&dll).unwrap();
    if a[0] == "x" {
        let r = e.open(Path::new(&a[1]), &OpenOptions::default()).unwrap().extract(Path::new(&a[2]), &ExtractOptions::default(), Arc::default()).unwrap();
        println!("{} files, {} errors, {} ms", r.files, r.errors.len(), start.elapsed().as_millis());
    } else {
        let format = if a[1].ends_with(".7z") { Format::SevenZip } else { Format::Zip };
        let password = (a[2] != "-").then(|| a[2].clone());
        let o = CreateOptions { format, level: Level::Fast, password };
        let p = e.create_archive(Path::new(&a[1]), &[a[3].clone().into()], &o, Arc::default()).unwrap();
        println!("{} {} ms", p.display(), start.elapsed().as_millis());
    }
}
