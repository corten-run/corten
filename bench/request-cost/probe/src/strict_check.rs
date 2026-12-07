//! The strict probe build checks its dispatch through the app, not the flag it prints at startup.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, ready};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};

pub(super) async fn check(strict: corten::App, batching: corten::App) -> io::Result<()> {
    for (app, strict) in [(strict, true), (batching, false)] {
        let (flushed, ends) = boundaries(app).await?;
        if (flushed == ends) != strict {
            return Err(io::Error::other(format!(
                "strict check must accept strict mode and reject batching (strict_pipelining={strict}): flushes {flushed:?}, answer ends {ends:?}"
            )));
        }
    }
    Ok(())
}

/// Queue the whole pipeline before accepting it, independent of TCP segmentation. The transport
/// records the bytes covered by each flush so batching cannot pass the check by splitting writes.
async fn boundaries(app: corten::App) -> io::Result<(Vec<usize>, Vec<usize>)> {
    const GET: &str = "GET / HTTP/1.1\r\nHost: localhost\r\n";
    let (mut client, pipe) = tokio::io::duplex(8192);
    client.write_all(format!("{GET}\r\n{GET}\r\n{GET}Connection: close\r\n\r\n").as_bytes()).await?;
    let flushed = Arc::new(Mutex::new(Vec::new()));
    let io = Flushed { pipe, flushed: flushed.clone(), written: 0 };
    let serve = corten::serve_on(vec![One(Some(io))], app);
    let mut wire = String::new();
    tokio::select! {
        result = serve => { result?; return Err(io::Error::other("probe stopped during the strict check")); }
        result = tokio::time::timeout(std::time::Duration::from_secs(5), client.read_to_string(&mut wire)) => { result??; }
    }
    let ends: Vec<_> = wire.match_indices("HTTP/1.1 200 ").skip(1).map(|(at, _)| at).chain([wire.len()]).collect();
    let flushed = flushed.lock().unwrap();
    if !wire.starts_with("HTTP/1.1 200 ")
        || ends.len() != 3
        || wire.matches("\r\n\r\n2\r\nok\r\n0\r\n\r\n").count() != 3
        || flushed.last() != ends.last()
    {
        return Err(io::Error::other(format!(
            "strict check expected three complete answers and a final flush: {flushed:?} vs {ends:?}; {wire:?}"
        )));
    }
    Ok((flushed.clone(), ends))
}

struct One(Option<Flushed>);

impl corten::Listener for One {
    type Io = Flushed;
    type Addr = ();

    async fn accept(&mut self) -> (Self::Io, ()) {
        match self.0.take() {
            Some(io) => (io, ()),
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<()> {
        Ok(())
    }
}

struct Flushed {
    pipe: DuplexStream,
    flushed: Arc<Mutex<Vec<usize>>>,
    written: usize,
}

impl AsyncRead for Flushed {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_read(cx, buf)
    }
}

impl AsyncWrite for Flushed {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        let wrote = ready!(Pin::new(&mut self.pipe).poll_write(cx, bytes))?;
        self.written += wrote;
        Poll::Ready(Ok(wrote))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(Pin::new(&mut self.pipe).poll_flush(cx))?;
        let mut flushed = self.flushed.lock().unwrap();
        if flushed.last().copied().unwrap_or(0) != self.written {
            flushed.push(self.written);
        }
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_shutdown(cx)
    }
}
