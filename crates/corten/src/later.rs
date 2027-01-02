//! PROTOTYPE: answers made in one turn of a worker are written together (`CORTEN_EXP_TUNE=later`,
//! or `later=8`): a connection with answers to send lets the tasks that are ready run first, and
//! writes at its next poll, among the others that did the same. The first answers after the
//! worker has waited, as many as the number says, are written at once.
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::sync::LazyLock;
use std::task::{Context, Poll};

/// Answers written at once after a wait, `u32::MAX` for all.
static FROM: LazyLock<u32> = LazyLock::new(|| {
    let tune = std::env::var("CORTEN_EXP_TUNE").unwrap_or_default();
    let Some(part) = tune.split(',').find(|part| *part == "later" || part.starts_with("later=")) else { return u32::MAX };
    part.split_once('=').map_or(0, |(_, from)| from.parse().expect("CORTEN_EXP_TUNE: a number"))
});

thread_local! {
    /// Connections that came to their write since this thread last waited.
    static CAME: Cell<u32> = const { Cell::new(0) };
}

/// The worker has nothing ready and is about to wait.
pub(crate) fn waits() {
    CAME.set(0);
}

/// Whether this connection's write is put off.
pub(crate) fn wanted() -> bool {
    let from = *FROM;
    if from == u32::MAX {
        return false;
    }
    let came = CAME.get();
    CAME.set(came.saturating_add(1));
    came >= from
}

/// Ready at its second poll, which comes after the tasks that are ready now.
#[derive(Default)]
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
