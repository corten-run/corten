//! A busy per-core worker sends the answers of several connections one after another, and not
//! each between two handlers ([Choice 79](../../../docs/design/079-per-core.md)).
//!
//! A connection that has answers to send and no more requests to answer lets the tasks that are
//! ready now run first ([`later`]), and sends when its own turn comes round again, among the other
//! connections that did the same. The system calls are the same ones; the code and data of a
//! handler, and those of a send, stay in the CPU's caches from one to the next.
//!
//! The first [`AT_ONCE`] answers after the worker has waited are sent at once: a worker with little to
//! do has no run of sends to gain from, and an answer does not wait for one. An answer that is put
//! off waits for tasks that are ready, never for time to pass or for the worker to be idle.
//!
//! Only on a worker of `per_core` ([`on_worker_thread`]), whose connections stay on its thread.
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// How many answers a worker sends at once after it has waited.
pub(crate) const AT_ONCE: u32 = 16;

thread_local! {
    /// Answers this worker has sent at once since it last waited, or [`AT_ONCE`] of them.
    /// `None` on any other thread.
    static SENT: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Marks the calling thread as a per-core worker's.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn on_worker_thread() {
    SENT.set(Some(0));
}

/// This thread's runtime has no task ready and is about to wait.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn waits() {
    if SENT.get().is_some() {
        SENT.set(Some(0));
    }
}

/// Whether a connection with answers to send should let the tasks that are ready run first.
#[inline]
pub(crate) fn put_off() -> bool {
    match SENT.get() {
        None => false,
        Some(AT_ONCE..) => true,
        Some(sent) => {
            SENT.set(Some(sent + 1));
            false
        }
    }
}

/// Ready once the tasks that are ready now have run. Not `tokio::task::yield_now`, which comes back
/// only after the runtime has asked the kernel for more, a call for each run of sends.
pub(crate) fn later() -> Later {
    Later(false)
}

pub(crate) struct Later(bool);

impl Future for Later {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) {
            return Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}
