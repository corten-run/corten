//! PROTOTYPE: a per-core worker on Tokio's `EventLoop` (1.55, `--cfg tokio_unstable`), whose wait
//! is Corten's own. `CORTEN_EXP_LOOP` chooses it: `epoll` waits for Tokio's epoll descriptor with
//! the nearest wait of `corten::time` as the timeout, in nanoseconds; `look` does the same, but after
//! a tick that ran tasks it ticks once more before it waits; `ring` waits in an io_uring that also
//! reads and writes the connections (`uring.rs`). None sets a `timerfd`. Unset, a worker is as it was.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::RawFd;
use std::sync::Arc;
use std::task::Wake;
use std::time::Duration;

use tokio::runtime::event_loop::Unparker;
use tokio::runtime::{Builder, Handle};

/// Tasks a tick runs: Tokio's own `event_interval`.
const TASKS: usize = 61;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Epoll,
    Look,
    Ring,
}

pub(crate) fn mode() -> Option<Mode> {
    match std::env::var("CORTEN_EXP_LOOP").as_deref() {
        Ok("epoll") => Some(Mode::Epoll),
        Ok("look") => Some(Mode::Look),
        Ok("ring") => Some(Mode::Ring),
        _ => None,
    }
}

struct Unpark(Unparker);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// A worker's thread, until `stop`.
pub(crate) fn run(
    mode: Mode,
    mut stop: tokio::sync::watch::Receiver<bool>,
    ready: &std::sync::mpsc::Sender<io::Result<Handle>>,
) {
    let tune = crate::uring::Tune::read();
    let built = Builder::new_current_thread().enable_all().build_event_loop().and_then(|el| {
        let fd = el.event_fd().ok_or_else(|| io::Error::other("no epoll descriptor"))?;
        let ending = if mode == Mode::Ring { Some(crate::uring::start(fd, el.unparker(), tune)?) } else { None };
        Ok((el, fd, ending))
    });
    // Dropped last to first: the ring ends before the loop whose descriptor it polls.
    let (mut el, fd, _ending) = match built {
        Ok(built) => built,
        Err(error) => return drop(ready.send(Err(error))),
    };
    let _hosted = crate::time::on_hosted_thread(el.handle(), Arc::new(Unpark(el.unparker())).into());
    let stopped = el.handle().spawn(async move { drop(stop.wait_for(|&stop| stop).await) });
    if ready.send(Ok(el.handle().clone())).is_err() {
        return;
    }
    let mut wakes = Vec::new();
    loop {
        let (ran, ()) = el.tick_with(TASKS, || {
            if mode == Mode::Ring {
                crate::uring::deliver(&mut wakes);
            }
            crate::time::host_look();
        });
        if stopped.is_finished() {
            return;
        }
        let mut sleep = el.next_sleep();
        if tune.round {
            sleep = sleep.map(|sleep| Duration::from_millis(sleep.as_nanos().div_ceil(1_000_000).try_into().unwrap_or(u64::MAX)));
        }
        let timeout = match (sleep, crate::time::host_next()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        match mode {
            Mode::Ring => crate::uring::wait(timeout),
            _ if timeout == Some(Duration::ZERO) => {}
            Mode::Look if ran > 0 => {}
            _ => wait(fd, timeout),
        }
    }
}

/// Waits for `fd` to be readable, for `timeout` at most.
fn wait(fd: RawFd, timeout: Option<Duration>) {
    let mut poll = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    let spec = timeout.map(|timeout| libc::timespec {
        tv_sec: timeout.as_secs().try_into().unwrap_or(libc::time_t::MAX),
        tv_nsec: timeout.subsec_nanos().into(),
    });
    let spec = spec.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: one descriptor, and both pointers live across the call. An error is a look too soon.
    unsafe { libc::ppoll(&raw mut poll, 1, spec, std::ptr::null()) };
}
