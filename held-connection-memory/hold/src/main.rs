//! Holds a fleet of keep-alive connections (plain or TLS 1.3) against a server, sending
//! `GET /baseline11?a=1&b=2` once per connection every `period` seconds, spread evenly over the
//! period by the bit-mirrored connection index (as gcannon's held-connection ramp does). Grows
//! the fleet a step at a time; at the end of each step's hold it reads the server's cgroup
//! memory and prints one JSON line.
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::Semaphore;

const BUCKETS: usize = 64 * 16;

struct Stats {
    connected: AtomicUsize,
    connect_errors: AtomicUsize,
    dropped: AtomicUsize,
    responses: AtomicU64,
    bad: AtomicU64,
    hist: Vec<AtomicU64>,
}

fn bucket(us: u64) -> usize {
    let v = us.max(1);
    let lz = 63 - v.leading_zeros() as usize;
    let sub = if lz >= 4 { ((v >> (lz - 4)) & 15) as usize } else { ((v << (4 - lz)) & 15) as usize };
    (lz * 16 + sub).min(BUCKETS - 1)
}

fn bucket_value(b: usize) -> u64 {
    let lz = b / 16;
    let sub = (b % 16) as u64;
    if lz >= 4 { (16 + sub) << (lz - 4) } else { (16 + sub) >> (4 - lz) }
}

impl Stats {
    fn record(&self, us: u64) {
        self.hist[bucket(us)].fetch_add(1, Relaxed);
        self.responses.fetch_add(1, Relaxed);
    }
    fn reset(&self) {
        for h in &self.hist {
            h.store(0, Relaxed);
        }
        self.responses.store(0, Relaxed);
        self.bad.store(0, Relaxed);
    }
    fn pct(&self, p: f64) -> u64 {
        let counts: Vec<u64> = self.hist.iter().map(|h| h.load(Relaxed)).collect();
        let total: u64 = counts.iter().sum();
        if total == 0 {
            return 0;
        }
        let want = ((total as f64) * p).ceil() as u64;
        let mut seen = 0;
        for (i, c) in counts.iter().enumerate() {
            seen += c;
            if seen >= want {
                return bucket_value(i);
            }
        }
        0
    }
}

#[derive(Debug)]
struct NoVerify(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for NoVerify {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

struct Args {
    port: u16,
    tls: bool,
    addrs: u8,
    steps: Vec<usize>,
    hold: u64,
    period: f64,
    threads: usize,
    connect_limit: usize,
    cgroup: Option<String>,
}

fn args() -> Args {
    let mut a = Args {
        port: 8080,
        tls: false,
        addrs: 8,
        steps: vec![1024],
        hold: 30,
        period: 4.0,
        threads: 8,
        connect_limit: 256,
        cgroup: None,
    };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        let next = || v[i + 1].clone();
        match v[i].as_str() {
            "--port" => a.port = next().parse().unwrap(),
            "--tls" => {
                a.tls = true;
                i += 1;
                continue;
            }
            "--addrs" => a.addrs = next().parse().unwrap(),
            "--steps" => a.steps = next().split(',').map(|s| s.parse().unwrap()).collect(),
            "--hold" => a.hold = next().parse().unwrap(),
            "--period" => a.period = next().parse().unwrap(),
            "--threads" => a.threads = next().parse().unwrap(),
            "--connect-limit" => a.connect_limit = next().parse().unwrap(),
            "--cgroup" => a.cgroup = Some(next()),
            other => panic!("unknown argument {other}"),
        }
        i += 2;
    }
    a
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

const REQUEST: &[u8] = b"GET /baseline11?a=1&b=2 HTTP/1.1\r\nHost: localhost\r\n\r\n";

async fn exchange(io: &mut dyn Io, buf: &mut Vec<u8>) -> io::Result<bool> {
    io.write_all(REQUEST).await?;
    io.flush().await?;
    buf.clear();
    loop {
        let mut chunk = [0u8; 2048];
        let n = io.read(&mut chunk).await?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&buf[..end]).unwrap_or("");
            let len = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            if buf.len() >= end + 4 + len {
                return Ok(head.starts_with("HTTP/1.1 200"));
            }
        }
    }
}

fn mirrored(index: usize) -> f64 {
    (index as u32).reverse_bits() as f64 / (u32::MAX as f64 + 1.0)
}

async fn connection(
    index: usize,
    a: Arc<Args>,
    tls: Option<tokio_rustls::TlsConnector>,
    stats: Arc<Stats>,
    gate: Arc<Semaphore>,
    epoch: Instant,
) {
    let permit = gate.acquire_owned().await.unwrap();
    let ip = Ipv4Addr::new(127, 0, 0, 1 + (index % a.addrs as usize) as u8);
    let addr = SocketAddr::from((ip, a.port));
    let tcp = match tokio::net::TcpStream::connect(addr).await {
        Ok(t) => t,
        Err(_) => {
            stats.connect_errors.fetch_add(1, Relaxed);
            return;
        }
    };
    let _ = tcp.set_nodelay(true);
    let mut io: Box<dyn Io> = match tls {
        Some(c) => match c.connect(ServerName::IpAddress(ip.into()), tcp).await {
            Ok(t) => Box::new(t),
            Err(_) => {
                stats.connect_errors.fetch_add(1, Relaxed);
                return;
            }
        },
        None => Box::new(tcp),
    };
    drop(permit);
    stats.connected.fetch_add(1, Relaxed);
    let period = Duration::from_secs_f64(a.period);
    let offset = period.mul_f64(mirrored(index));
    let mut buf = Vec::with_capacity(512);
    // The first request at the connection's next slot.
    let now = epoch.elapsed();
    let mut k = ((now.saturating_sub(offset)).as_secs_f64() / a.period).ceil() as u32;
    loop {
        let at = epoch + offset + period * k;
        tokio::time::sleep_until(at.into()).await;
        match exchange(&mut *io, &mut buf).await {
            Ok(ok) => {
                if !ok {
                    stats.bad.fetch_add(1, Relaxed);
                }
                stats.record(at.elapsed().as_micros() as u64);
            }
            Err(_) => {
                stats.dropped.fetch_add(1, Relaxed);
                stats.connected.fetch_sub(1, Relaxed);
                return;
            }
        }
        k += 1;
        let late = epoch.elapsed();
        while epoch + offset + period * k < epoch + late {
            k += 1;
        }
    }
}

fn read_cgroup(dir: &str) -> String {
    let current = std::fs::read_to_string(format!("{dir}/memory.current")).unwrap_or_default();
    let stat = std::fs::read_to_string(format!("{dir}/memory.stat")).unwrap_or_default();
    let mut fields = vec![format!("\"memory_current\":{}", current.trim())];
    for line in stat.lines() {
        let mut it = line.split_whitespace();
        if let (Some(k), Some(v)) = (it.next(), it.next())
            && ["anon", "file", "kernel", "kernel_stack", "sock", "slab", "slab_reclaimable", "slab_unreclaimable", "inactive_file", "percpu", "pagetables"].contains(&k)
        {
            fields.push(format!("\"{k}\":{v}"));
        }
    }
    fields.join(",")
}

fn main() {
    let a = Arc::new(args());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(a.threads).enable_all().build().unwrap();
    rt.block_on(async move {
        let tls = a.tls.then(|| {
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let mut config = rustls::ClientConfig::builder_with_provider(provider.clone())
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(NoVerify(provider)))
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            config.resumption = rustls::client::Resumption::disabled();
            tokio_rustls::TlsConnector::from(Arc::new(config))
        });
        let stats = Arc::new(Stats {
            connected: AtomicUsize::new(0),
            connect_errors: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            responses: AtomicU64::new(0),
            bad: AtomicU64::new(0),
            hist: (0..BUCKETS).map(|_| AtomicU64::new(0)).collect(),
        });
        let gate = Arc::new(Semaphore::new(a.connect_limit));
        let epoch = Instant::now();
        let mut opened = 0;
        for &target in &a.steps {
            let started = Instant::now();
            while opened < target {
                tokio::spawn(connection(opened, a.clone(), tls.clone(), stats.clone(), gate.clone(), epoch));
                opened += 1;
            }
            loop {
                let up = stats.connected.load(Relaxed) + stats.connect_errors.load(Relaxed) + stats.dropped.load(Relaxed);
                if up >= target || started.elapsed() > Duration::from_secs(300) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let connect_s = started.elapsed().as_secs_f64();
            // Settle a period, then measure the hold window.
            tokio::time::sleep(Duration::from_secs_f64(a.period + 1.0)).await;
            stats.reset();
            let window = Instant::now();
            tokio::time::sleep(Duration::from_secs(a.hold)).await;
            let secs = window.elapsed().as_secs_f64();
            let mem = a.cgroup.as_deref().map(read_cgroup).unwrap_or_default();
            println!(
                "{{\"step\":{target},\"connected\":{},\"connect_errors\":{},\"dropped\":{},\"connect_s\":{connect_s:.1},\"rps\":{:.0},\"bad\":{},\"p50_us\":{},\"p99_us\":{},{mem}}}",
                stats.connected.load(Relaxed),
                stats.connect_errors.load(Relaxed),
                stats.dropped.load(Relaxed),
                stats.responses.load(Relaxed) as f64 / secs,
                stats.bad.load(Relaxed),
                stats.pct(0.5),
                stats.pct(0.99),
            );
        }
        std::process::exit(0);
    });
}
