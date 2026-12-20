//! Held connections over TLS: how many bytes a server made with `corten::serve_wrapped` and
//! tokio-rustls keeps for each connection that has had one request answered.
//!
//! `tls-held serve <port> <tls|plain> <certs>` serves `GET /pipeline` on the loopback address on one thread
//! (a current-thread runtime, as the Request Cost probe has), through `serve_wrapped` with a
//! tokio-rustls acceptor as its step, or through `serve_on` for `plain`. On SIGUSR1 it prints
//! jemalloc's live bytes with the Request Cost probe's own reader (`idle_memory.rs`, copied from
//! `bench/request-cost/probe/src`), so the figure is the one the kit's idle reading decides on.
//! Started with no jemalloc preloaded, it prints glibc's figure in the same frame: the bytes of
//! its chunks in use, headers included (`mallinfo2`'s `uordblks`), and those of chunks it mapped
//! one by one (`hblkhd`).
//!
//! `tls-held hold <port> <tls|plain> <connections> <keep|close>` opens the connections 64 at a
//! time, completes a TLS 1.3 handshake on each (no resumption), sends one request and reads its
//! answer, prints `HELD <connections>`, and with `keep` holds them until its input ends.
use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;

use corten::prelude::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime, pem::PemObject};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

mod idle_memory;

/// glibc's own account of the heap, for a server started without jemalloc.
mod glibc_memory {
    use std::io::{self, Write};
    use tokio::signal::unix::{SignalKind, signal};

    /// `struct mallinfo2` (glibc 2.33 and later): ten `size_t` fields.
    #[repr(C)]
    struct Mallinfo2 {
        arena: usize,
        ordblks: usize,
        smblks: usize,
        hblks: usize,
        hblkhd: usize,
        usmblks: usize,
        fsmblks: usize,
        uordblks: usize,
        fordblks: usize,
        keepcost: usize,
    }

    unsafe extern "C" {
        fn mallinfo2() -> Mallinfo2;
    }

    /// On SIGUSR1, one `IDLE_ALLOCATOR` frame: `live` is the bytes of chunks in use, in every
    /// arena, with the chunks mapped one by one.
    pub fn start() -> io::Result<()> {
        let mut requests = signal(SignalKind::user_defined1())?;
        tokio::spawn(async move {
            while requests.recv().await.is_some() {
                // SAFETY: mallinfo2 takes nothing and returns its struct by value.
                let info = unsafe { mallinfo2() };
                let live = info.uordblks + info.hblkhd;
                let _ = writeln!(
                    io::stdout().lock(),
                    "IDLE_ALLOCATOR {{\"live\":{live},\"uordblks\":{},\"hblkhd\":{},\"arena\":{},\"fordblks\":{}}}",
                    info.uordblks, info.hblkhd, info.arena, info.fordblks
                );
            }
        });
        Ok(())
    }
}

#[corten::routes(api = Root)]
mod url {
    #[route("/")]
    pub struct Root;

    #[route("/pipeline", get = pipeline)]
    pub struct Pipeline;
}

async fn pipeline() -> &'static str {
    "ok"
}

fn acceptor(certs: &str) -> Result<tokio_rustls::TlsAcceptor, Box<dyn std::error::Error>> {
    let chain = CertificateDer::pem_file_iter(format!("{certs}/server.crt"))?.collect::<Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(format!("{certs}/server.key"))?;
    let mut config = rustls::ServerConfig::builder().with_no_client_auth().with_single_cert(chain, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

async fn serve(port: u16, mode: &str, certs: &str) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!(
        "sizes: ServerConnection {} TlsStream<TcpStream> {} TcpStream {}",
        size_of::<rustls::ServerConnection>(),
        size_of::<tokio_rustls::server::TlsStream<tokio::net::TcpStream>>(),
        size_of::<tokio::net::TcpStream>()
    );
    // jemalloc where it is preloaded (the kit's reader finds its `mallctl`), glibc otherwise.
    if idle_memory::mallctl().is_ok() {
        idle_memory::start()?;
    } else {
        eprintln!("allocator: glibc");
        glibc_memory::start()?;
    }
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let app = App::new(Routes::new()).api(url::api);
    match mode {
        "tls" => {
            let acceptor = acceptor(certs)?;
            Ok(corten::serve_wrapped(vec![listener], move |tcp| acceptor.accept(tcp), app).await?)
        }
        "plain" => Ok(corten::serve_on(vec![listener], app).await?),
        other => Err(format!("mode is tls or plain, not {other}").into()),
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

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

const REQUEST: &[u8] = b"GET /pipeline HTTP/1.1\r\nHost: localhost\r\n\r\n";

/// One request and its whole answer, which must be a 200 whose body is `ok`.
async fn exchange(io: &mut dyn Io) -> io::Result<()> {
    io.write_all(REQUEST).await?;
    io.flush().await?;
    let mut answer = Vec::with_capacity(512);
    loop {
        let mut chunk = [0u8; 2048];
        let n = io.read(&mut chunk).await?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        answer.extend_from_slice(&chunk[..n]);
        if let Some(end) = answer.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&answer[..end]).unwrap_or("");
            let len = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok())?
                })
                .ok_or_else(|| io::Error::other("an answer without a content-length"))?;
            if answer.len() >= end + 4 + len {
                return if head.starts_with("HTTP/1.1 200") && &answer[end + 4..] == b"ok" {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("not the answer: {}", String::from_utf8_lossy(&answer))))
                };
            }
        }
    }
}

async fn open(port: u16, tls: Option<tokio_rustls::TlsConnector>) -> io::Result<Box<dyn Io>> {
    let tcp = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    tcp.set_nodelay(true)?;
    let mut io: Box<dyn Io> = match tls {
        Some(connector) => {
            let name = ServerName::IpAddress(Ipv4Addr::LOCALHOST.into());
            Box::new(connector.connect(name, tcp).await?)
        }
        None => Box::new(tcp),
    };
    exchange(&mut *io).await?;
    Ok(io)
}

async fn hold(port: u16, mode: &str, connections: usize, keep: bool) -> Result<(), Box<dyn std::error::Error>> {
    let tls = match mode {
        "tls" => {
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let mut config = rustls::ClientConfig::builder_with_provider(provider.clone())
                .with_protocol_versions(&[&rustls::version::TLS13])?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(NoVerify(provider)))
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            config.resumption = rustls::client::Resumption::disabled();
            Some(tokio_rustls::TlsConnector::from(Arc::new(config)))
        }
        "plain" => None,
        other => return Err(format!("mode is tls or plain, not {other}").into()),
    };
    // 64 openers take the connections in turn, as the kit's idle reading opens them.
    let next = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut openers = Vec::new();
    for _ in 0..connections.min(64) {
        let (next, tls) = (next.clone(), tls.clone());
        openers.push(tokio::spawn(async move {
            let mut mine = Vec::new();
            while next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < connections {
                mine.push(open(port, tls.clone()).await?);
            }
            Ok::<_, io::Error>(mine)
        }));
    }
    let mut all = Vec::with_capacity(connections);
    for opener in openers {
        all.extend(opener.await??);
    }
    println!("HELD {}", all.len());
    if keep {
        // Until the input ends, with every connection open and nothing sent.
        tokio::task::spawn_blocking(|| io::copy(&mut io::stdin(), &mut io::sink())).await??;
    }
    drop(all);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["serve", port, mode, certs] => tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(serve(port.parse()?, mode, certs)),
        ["hold", port, mode, connections, keep @ ("keep" | "close")] => tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()?
            .block_on(hold(port.parse()?, mode, connections.parse()?, keep == "keep")),
        _ => Err("usage: tls-held serve <port> <tls|plain> <certs> | tls-held hold <port> <tls|plain> <connections> <keep|close>".into()),
    }
}