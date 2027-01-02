//! Lists the asset files the game reads, and stamps the page with its WebAssembly module's contents, so that a
//! browser never pairs a new page with an old module.
use std::{env, fs, hash::*, path::Path};

fn walk(dir: &Path, out: &mut Vec<String>) {
    let mut all: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort();
    for p in all {
        let name = p.to_str().unwrap();
        if name == "../assets/portraits" { continue }
        if p.is_dir() {
            walk(&p, out)
        } else if [".abm", ".abt", "font.r8", "font.txt", ".webp"].iter().any(|end| name.ends_with(end)) {
            out.push(format!("{} {}", fs::metadata(&p).unwrap().len(), name.trim_start_matches("../")));
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../assets");
    println!("cargo:rerun-if-changed=../build/play/game.wasm");
    let mut files = vec![];
    walk(Path::new("../assets"), &mut files);
    println!("cargo:rerun-if-changed=../web/titles");
    walk(Path::new("../web/titles"), &mut files);
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("files.txt"), files.join("\n")).unwrap();
    let mut h = DefaultHasher::new();
    fs::read("../build/play/game.wasm").unwrap_or_default().hash(&mut h);
    println!("cargo:rustc-env=GAME_STAMP={:x}", h.finish());
}
