// Serve with a listening socket for each worker on the side whose Corten has
// App::per_core_sockets, and with the shared queue on a side without it, so one probe
// source reads the shared queue against the option.
fn main() {
    let app = "../work/crates/corten/src/app.rs";
    println!("cargo::rerun-if-changed={app}");
    println!("cargo::rustc-check-cfg=cfg(per_core_sockets)");
    let source = std::fs::read_to_string(app).expect("the side's Corten tree at ../work");
    if source.contains("pub fn per_core_sockets(") {
        println!("cargo::rustc-cfg=per_core_sockets");
    }
}
