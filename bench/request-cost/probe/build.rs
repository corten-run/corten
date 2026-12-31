// Whether the counted commit's Corten has the words a route names the stages it goes without by
// (`corten::stage`, docs/router-layers.md step 5): the `words-*` configurations then name them,
// and on a commit without them serve the same routes keeping every stage (src/words.rs). The
// `error-pages` configuration is only on a commit with them. A write names them since step 6: the
// commits between, whose `stage.rs` holds every word to a read, keep every stage on `words-write`.
// And whether it has `Server`, which serves a tower service with no `App`: the `server-*`
// configurations are only on a commit with it (src/server.rs). And whether an app gives the server
// it is served by (`App::server`): `server-app` then serves the app on it, and on a commit without
// it with `serve_on`, which is the same server. And whether typed routes can be served with no app
// (`Router::of`): `server-alone` then does, and on a commit without it serves the app. And whether
// one handler can be served with the floor around it (`corten::stage::Floor`): `server-floor` then
// does, and on a commit without it serves the app, for its `unstaged` `GET /pipeline`. And whether
// a relay takes a `RelayRequest`, and may say `unchecked_origin`, which src/relay.rs does where it
// can. And whether a tunnel's handler is given its admission (`corten::upgrade::Connect`): on a
// commit without it the `tunnel` configuration takes the whole request and calls
// `corten::upgrade::tunnel`.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory");
    let source = std::path::Path::new(&manifest).join("../work/crates/corten/src");
    let (stage, app, relay) = (source.join("stage.rs"), source.join("app.rs"), source.join("relay.rs"));
    let (upgrade, alone) = (source.join("upgrade.rs"), source.join("app_alone.rs"));
    println!("cargo::rustc-check-cfg=cfg(corten_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_write_words)");
    println!("cargo::rustc-check-cfg=cfg(corten_server)");
    println!("cargo::rustc-check-cfg=cfg(corten_app_server)");
    println!("cargo::rustc-check-cfg=cfg(corten_relay_request)");
    println!("cargo::rustc-check-cfg=cfg(corten_unchecked_origin)");
    println!("cargo::rustc-check-cfg=cfg(corten_connect)");
    println!("cargo::rustc-check-cfg=cfg(corten_router_of)");
    println!("cargo::rustc-check-cfg=cfg(corten_floor)");
    println!("cargo::rerun-if-changed={}", stage.display());
    println!("cargo::rerun-if-changed={}", app.display());
    println!("cargo::rerun-if-changed={}", relay.display());
    println!("cargo::rerun-if-changed={}", upgrade.display());
    println!("cargo::rerun-if-changed={}", alone.display());
    if let Ok(source) = std::fs::read_to_string(&stage) {
        println!("cargo::rustc-cfg=corten_words");
        if !source.contains("pub trait ReadsNoBody {}") {
            println!("cargo::rustc-cfg=corten_write_words");
        }
        if source.contains("pub trait UncheckedOrigin") {
            println!("cargo::rustc-cfg=corten_unchecked_origin");
        }
        if source.contains("pub use crate::floor::") {
            println!("cargo::rustc-cfg=corten_floor");
        }
    }
    let app = std::fs::read_to_string(&app).unwrap_or_default();
    if app.contains("pub struct Server(") {
        println!("cargo::rustc-cfg=corten_server");
    }
    if app.contains("pub fn server(&self) -> Server") {
        println!("cargo::rustc-cfg=corten_app_server");
    }
    if std::fs::read_to_string(&relay).is_ok_and(|relay| relay.contains("pub struct RelayRequest")) {
        println!("cargo::rustc-cfg=corten_relay_request");
    }
    if std::fs::read_to_string(&upgrade).is_ok_and(|upgrade| upgrade.contains("pub struct Connect {")) {
        println!("cargo::rustc-cfg=corten_connect");
    }
    if std::fs::read_to_string(&alone).is_ok_and(|alone| alone.contains("pub fn of(policy: Policy) -> Alone")) {
        println!("cargo::rustc-cfg=corten_router_of");
    }
}
