//! Only the stalled-offer request-cost case uses this transport. The real TCP socket can
//! still write after the client sends FIN. Turn that EOF into a read error, but only after
//! Corten has tried to write and been made to wait.

use std::{
    io,
    pin::Pin,
    task::{Context, Poll, Waker, ready},
};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

pub(super) struct StalledOffer<I> {
    io: I,
    stalled: bool,
    eof: Option<Waker>,
    failed: bool,
}

impl<I> StalledOffer<I> {
    pub(super) fn new(io: I) -> Self {
        Self { io, stalled: false, eof: None, failed: false }
    }

    fn wait_to_write(&mut self) -> bool {
        if self.failed {
            return false;
        }
        if !self.stalled {
            self.stalled = true;
            if let Some(reader) = &self.eof {
                reader.wake_by_ref(); // A read has become ready, not a stalled write.
            }
        }
        true
    }
}

impl<I: AsyncRead + Unpin> AsyncRead for StalledOffer<I> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if bytes.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if self.eof.is_none() {
            let before = bytes.filled().len();
            ready!(Pin::new(&mut self.io).poll_read(cx, bytes))?;
            if bytes.filled().len() != before {
                return Poll::Ready(Ok(()));
            }
        }
        if !self.stalled {
            self.eof = Some(cx.waker().clone());
            return Poll::Pending;
        }
        self.eof = None;
        self.failed = true;
        Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into()))
    }
}

impl<I: AsyncWrite + Unpin> AsyncWrite for StalledOffer<I> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        if self.wait_to_write() { Poll::Pending } else { Pin::new(&mut self.io).poll_write(cx, bytes) }
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        if self.wait_to_write() { Poll::Pending } else { Pin::new(&mut self.io).poll_write_vectored(cx, bytes) }
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}
