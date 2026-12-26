// Whether the counted commit's Corten has the words a route names the stages it goes without by
// (`corten::stage`, docs/router-layers.md step 5): the `words-*` configurations then name them,
// and on a commit without them serve the same routes keeping every stage (src/words.rs). The
// `error-pages` configuration is only on a commit with them. And whether it has `Server`, which
// serves a tower service with no `App`: the `server-*` configurations are only on a commit with
// it (src/server.rs).
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let source = std::path::Path::new(&manifest).join("../work/crates/corten/src");
    let (stage, app) = (source.join("stage.rs"), source.join("app.rs"));
    println!("cargo::rustc-check-cfg=cfg(corten_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_server)");
    println!("cargo::rerun-if-changed={}", stage.display());
    println!("cargo::rerun-if-changed={}", app.display());
    if stage.exists() {
        println!("cargo::rustc-cfg=corten_words");
    }
    if std::fs::read_to_string(&app).is_ok_and(|app| app.contains("pub struct Server(")) {
        println!("cargo::rustc-cfg=corten_server");
    }
}
