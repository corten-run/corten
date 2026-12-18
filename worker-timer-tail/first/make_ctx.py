"""Build the scale-timer screen's docker contexts: one per arm, each the arena entry (timer-throughput's,
unchanged but for its wait and, in the diagnostic arms, a lateness histogram and a /diag route) with
Corten's source at the arm's commit. Usage: python make_ctx.py <repo> <out dir>"""
import io, subprocess, sys, tarfile
from pathlib import Path

E = Path(__file__).resolve().parent / "entry"
REPO, OUT = Path(sys.argv[1]), Path(sys.argv[2])
ARMS = {  # arm: (commit, tokio sleep?, diagnostics?)
    "m": ("0a7aac15e0", True, False),
    "p3": ("lane/scale-timer", False, False),
    "pa": ("lane/scale-timer-pa", False, False),
    "pd": ("lane/scale-timer-pd", False, False),
    "mx": ("0a7aac15e0", True, True),
    "p3x": ("lane/scale-timer-p3x", False, True),
    "pax": ("lane/scale-timer-pax", False, True),
    "pdx": ("lane/scale-timer-pdx", False, True),
}

LAT = '''
/// Screen-only: how late each `/delay` wait resumed its handler, per thread.
mod lat {
    use std::cell::OnceCell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    const N: usize = 281;
    static ALL: Mutex<Vec<Arc<[AtomicU64; N]>>> = Mutex::new(Vec::new());
    thread_local! { static MINE: OnceCell<Arc<[AtomicU64; N]>> = const { OnceCell::new() }; }
    fn bucket(d: Duration) -> usize {
        let us = d.as_micros() as u64;
        if us < 2_000 { (us / 20) as usize } else if us < 20_000 { 100 + ((us - 2_000) / 200) as usize }
        else if us < 200_000 { 190 + ((us - 20_000) / 2_000) as usize } else { 280 }
    }
    pub fn record(d: Duration) {
        MINE.with(|m| {
            m.get_or_init(|| {
                let a: Arc<[AtomicU64; N]> = Arc::new(std::array::from_fn(|_| AtomicU64::new(0)));
                ALL.lock().unwrap().push(a.clone());
                a
            })[bucket(d)]
                .fetch_add(1, Relaxed);
        });
    }
    pub fn report() -> String {
        let all = ALL.lock().unwrap();
        let rows: Vec<String> = all.iter().map(|a| {
            let v: Vec<String> = a.iter().map(|x| x.load(Relaxed).to_string()).collect();
            format!("[{}]", v.join(","))
        }).collect();
        format!("[{}]", rows.join(","))
    }
}
'''


def entry(tokio: bool, diag: bool, corten_diag: bool) -> str:
    src = (E / "src" / "main.rs").read_text()
    old = '''async fn delay(Params(at): Params<url::Delay>) -> String {
    if at.ms > 0 {
        tokio::time::sleep(Duration::from_millis(at.ms)).await;
    }
    at.ms.to_string()
}'''
    assert src.count(old) == 1
    sleep = "tokio::time::sleep" if tokio else "corten::time::sleep"
    if not diag:
        return src.replace(old, old.replace("tokio::time::sleep", sleep))
    new = f'''async fn delay(Params(at): Params<url::Delay>) -> String {{
    if at.ms > 0 {{
        let wait = Duration::from_millis(at.ms);
        let start = std::time::Instant::now();
        {sleep}(wait).await;
        lat::record(start.elapsed().saturating_sub(wait));
    }}
    at.ms.to_string()
}}

/// Screen-only: the lateness histograms, and Corten's timer counters where it has them.
async fn diag() -> String {{
    format!("{{{{\\"entry\\":{{}},\\"corten\\":{{}}}}}}", lat::report(), {"corten::time::screen::report()" if corten_diag else '"null"'})
}}
{LAT}'''
    src = src.replace(old, new)
    route = '''    #[route("/echo", post = echo)]'''
    assert src.count(route) == 1
    src = src.replace(route, '''    #[route("/diag", get = diag)]
    pub struct Diag;

''' + route)
    return src


def add(tf: tarfile.TarFile, name: str, data: bytes, mode=0o644):
    info = tarfile.TarInfo(name)
    info.size, info.mode, info.mtime = len(data), mode, 0
    tf.addfile(info, io.BytesIO(data))


OUT.mkdir(parents=True, exist_ok=True)
for arm, (commit, tokio, diag) in ARMS.items():
    sha = subprocess.run(["git", "-C", str(REPO), "rev-parse", commit], check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    corten = subprocess.run(["git", "-C", str(REPO), "archive", "--format=tar", "--prefix=corten/", sha], check=True, stdout=subprocess.PIPE).stdout
    with tarfile.open(OUT / f"ctx-{arm}.tar", "w") as tf:
        with tarfile.open(fileobj=io.BytesIO(corten)) as src:
            for m in src.getmembers():
                tf.addfile(m, src.extractfile(m) if m.isfile() else None)
        for f in ("Dockerfile", "Cargo.toml", "Cargo.lock", "train.py", "meta.json"):
            add(tf, f, (E / f).read_bytes())
        add(tf, "src/main.rs", entry(tokio, diag, diag and not tokio).encode())
        add(tf, "ARM", f"{arm} {sha}\n".encode())
    print(arm, sha)
