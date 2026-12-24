// Whether the counted commit's Corten has the words a route names the stages it goes without by
// (`corten::stage`, docs/router-layers.md step 5): the `words-*` configurations then name them,
// and on a commit without them serve the same routes keeping every stage (src/words.rs). The
// `error-pages` configuration is only on a commit with them. A write names them since step 6: the
// commits between, whose `stage.rs` holds every word to a read, keep every stage on `words-write`.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let stage = std::path::Path::new(&manifest).join("../work/crates/corten/src/stage.rs");
    println!("cargo::rustc-check-cfg=cfg(corten_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_write_words)");
    println!("cargo::rerun-if-changed={}", stage.display());
    if let Ok(source) = std::fs::read_to_string(&stage) {
        println!("cargo::rustc-cfg=corten_words");
        if !source.contains("pub trait ReadsNoBody {}") {
            println!("cargo::rustc-cfg=corten_write_words");
        }
    }
}
