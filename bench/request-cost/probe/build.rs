// Whether the counted commit's Corten has the words a route names the stages it goes without by
// (`corten::stage`, docs/router-layers.md step 5): the `words-*` configurations then name them,
// and on a commit without them serve the same routes keeping every stage (src/words.rs). The
// `error-pages` configuration is only on a commit with them. A write names them since step 6: the
// commits between, whose `stage.rs` holds every word to a read, keep every stage on `words-write`.
// And whether it has `Server`, which serves a tower service with no `App`: the `server-*`
// configurations are only on a commit with it (src/server.rs). And whether an app gives the server
// it is served by (`App::server`): `server-app` then serves the app on it, and on a commit
// without it with `serve_on`, which is the same server.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let source = std::path::Path::new(&manifest).join("../work/crates/corten/src");
    let (stage, app) = (source.join("stage.rs"), source.join("app.rs"));
    println!("cargo::rustc-check-cfg=cfg(corten_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_write_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_server)");
    println!("cargo::rustc-check-cfg=cfg(corten_app_server)");
    println!("cargo::rerun-if-changed={}", stage.display());
    println!("cargo::rerun-if-changed={}", app.display());
    if let Ok(source) = std::fs::read_to_string(&stage) {
        println!("cargo::rustc-cfg=corten_words");
        if !source.contains("pub trait ReadsNoBody {}") {
            println!("cargo::rustc-cfg=corten_write_words");
        }
    }
    let app = std::fs::read_to_string(&app).unwrap_or_default();
    if app.contains("pub struct Server(") {
        println!("cargo::rustc-cfg=corten_server");
    }
    if app.contains("pub fn server(&self) -> Server") {
        println!("cargo::rustc-cfg=corten_app_server");
    }
}
