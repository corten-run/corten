// Whether the side's Corten has the word: the relay says it there, and is the same route without it on
// the other side.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let stage = std::path::Path::new(&manifest).join("../work/crates/corten/src/stage.rs");
    println!("cargo::rustc-check-cfg=cfg(corten_unchecked_origin)");
    println!("cargo::rerun-if-changed={}", stage.display());
    if std::fs::read_to_string(&stage).expect("the side's stage.rs").contains("pub trait UncheckedOrigin") {
        println!("cargo::rustc-cfg=corten_unchecked_origin");
    }
}