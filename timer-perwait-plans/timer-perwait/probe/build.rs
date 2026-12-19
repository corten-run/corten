// Wait with corten::time on the side whose Corten has it, and with tokio::time on a side without
// it, so one probe source reads an app's wait on Tokio's timer against the worker's own.
fn main() {
    let time = "../work/crates/corten/src/time.rs";
    println!("cargo::rerun-if-changed={time}");
    println!("cargo::rustc-check-cfg=cfg(corten_time)");
    if std::path::Path::new(time).exists() {
        println!("cargo::rustc-cfg=corten_time");
    }
}
