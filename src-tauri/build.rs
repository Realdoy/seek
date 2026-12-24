fn main() {
    news();
    tauri_build::build()
}

/// Every docs/release-notes-<version>.md goes into Seek (src/news.rs), so it can
/// say what's new without asking the internet.
fn news() {
    let docs = std::path::Path::new("../docs");
    println!("cargo:rerun-if-changed=../docs");
    let mut all = serde_json::Map::new();
    for e in std::fs::read_dir(docs).expect("docs/").flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(version) = name.strip_prefix("release-notes-").and_then(|n| n.strip_suffix(".md")) else { continue };
        println!("cargo:rerun-if-changed=../docs/{name}");
        all.insert(version.into(), std::fs::read_to_string(e.path()).expect("a release text in UTF-8").replace('\r', "").into());
    }
    let out = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("news.json");
    std::fs::write(out, serde_json::to_vec(&all).unwrap()).unwrap();
}
