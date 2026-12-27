//! Work that lives as long as the app ([`crate::App::task`]): started by [`crate::serve`], told to
//! stop when shutdown begins ([`crate::Abort::Shutdown`]) and waited for up to the app's grace.

use std::{
    future::Future,
    panic::AssertUnwindSafe,
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use crate::{Abort, Signal};

type Start = Box<dyn FnOnce(Signal) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>;

/// A task given to [`crate::App::task`], not started yet.
pub(crate) struct Task {
    pub(crate) name: &'static str,
    pub(crate) start: Start,
}

/// The app's tasks once started, with the signal they share.
pub(crate) struct Running {
    signal: Signal,
    tasks: Vec<(&'static str, tokio::task::JoinHandle<()>)>,
}

impl Running {
    /// Starts every task; one that panics is logged with its name and ends there (restarting it
    /// is the app's choice).
    /// `signal` is the app's, which work its handlers finish shares ([`Finishing::signal`]).
    pub(crate) fn start(tasks: Vec<Task>, signal: Signal) -> Self {
        let tasks = tasks
            .into_iter()
            .map(|task| {
                let run = Logged { name: task.name, run: (task.start)(signal.clone()), signal: signal.clone() };
                (task.name, tokio::spawn(run))
            })
            .collect();
        Running { signal, tasks }
    }

    /// Tells every task, and the work handlers finish, to stop ([`Abort::Shutdown`]).
    pub(crate) fn stop(&self) {
        self.signal.abort(Abort::Shutdown);
    }

    /// Waits for the tasks until `until`, then ends the ones still running and logs their names.
    pub(crate) async fn finish(self, until: tokio::time::Instant, grace: Duration) {
        self.stop();
        let mut late = Vec::new();
        for (name, mut task) in self.tasks {
            if tokio::time::timeout_at(until, &mut task).await.is_err() {
                task.abort();
                late.push(name);
            }
        }
        if !late.is_empty() {
            tracing::warn!("corten: ended tasks still running {grace:?} after shutdown began: {}", late.join(", "));
        }
    }
}

/// Work handlers finish whether or not they are dropped ([`Signal::finish`]): told to stop when
/// shutdown begins, by the signal the app's tasks share, and waited for after them, within the
/// same grace.
#[derive(Default)]
pub(crate) struct Finishing {
    stop: Signal,
    running: std::sync::atomic::AtomicUsize,
    idle: tokio::sync::Notify,
}

/// One piece of work [`Finishing`] counts, until it is dropped.
pub(crate) struct Counted(std::sync::Arc<Finishing>);

/// The number of a server that is serving, which each of its connections carries beside its
/// peer and lends to the thread while it polls a request (`crate::client::WithPeer`): two
/// bytes that fill padding wherever the peer is kept, so no request is larger for them and
/// none reads them. What asks for the server reads the number and looks it up ([`SERVERS`]):
/// the work a handler finishes, a kept page made again and a live stream as it is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Serves([u8; 2]);

impl Serves {
    /// No server: a connection of a tower service's, a test's call, a request on another task.
    pub(crate) const NONE: Serves = Serves([0; 2]);

    /// The servers one number can tell apart at a time; one that starts beyond them has no
    /// number, and its requests are as on another task.
    const MOST: usize = (u16::MAX as usize - 1) / 2;

    fn of(at: usize, alone: bool) -> Serves {
        Serves((((at as u16 + 1) << 1) | u16::from(alone)).to_ne_bytes())
    }

    fn at(self) -> Option<usize> {
        (u16::from_ne_bytes(self.0) >> 1).checked_sub(1).map(usize::from)
    }

    /// Its server was given a router alone, so the work its handlers finish is the server's.
    fn alone(self) -> bool {
        u16::from_ne_bytes(self.0) & 1 == 1
    }
}

/// The work of each server serving now, at its number. Locked to write as a server starts and
/// returns, and to read by what asks for its server; no request that asks for none comes here.
static SERVERS: std::sync::RwLock<Vec<Option<std::sync::Arc<Finishing>>>> = std::sync::RwLock::new(Vec::new());

/// A server while it serves: its number is its own until this is dropped.
pub(crate) struct Serving(Serves);

impl Serving {
    /// Gives a starting server its number, for `work`: what it tells of its stop and waits for.
    /// `alone`: it was given a router without its app, which another server may serve as well,
    /// so the work its handlers finish is counted here and not with the app's.
    pub(crate) fn begin(work: &std::sync::Arc<Finishing>, alone: bool) -> Serving {
        let mut servers = SERVERS.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        let at = servers.iter().position(Option::is_none).unwrap_or(servers.len());
        if at >= Serves::MOST {
            return Serving(Serves::NONE);
        }
        if at == servers.len() {
            servers.push(None);
        }
        servers[at] = Some(work.clone());
        Serving(Serves::of(at, alone))
    }

    pub(crate) fn number(&self) -> Serves {
        self.0
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(at) = self.0.at() {
            SERVERS.write().unwrap_or_else(std::sync::PoisonError::into_inner)[at] = None;
        }
    }
}

/// The work of the server with this number, while it serves.
fn serving(server: Serves) -> Option<std::sync::Arc<Finishing>> {
    let at = server.at()?;
    SERVERS.read().unwrap_or_else(std::sync::PoisonError::into_inner).get(at)?.clone()
}

impl Finishing {
    /// Where the request being polled on this thread counts the work it finishes, given its
    /// app's: with the server that accepted its connection where that server was given the
    /// router alone, so a second server of the same router is not told of this one's stop;
    /// else with the app, which one server serves.
    pub(crate) fn of(app: &std::sync::Arc<Finishing>) -> std::sync::Arc<Finishing> {
        let server = crate::client::server();
        if server.alone() {
            if let Some(own) = serving(server) {
                return own;
            }
        }
        app.clone()
    }

    /// The stop of the server that accepted the connection of the request being polled on this
    /// thread: none for a tower service's server, or on another task.
    pub(crate) fn stop_here() -> Option<Signal> {
        serving(crate::client::server()).map(|work| work.stop.clone())
    }

    /// Counts one piece of work until the guard is dropped.
    pub(crate) fn enter(self: &std::sync::Arc<Self>) -> Counted {
        self.running.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        Counted(self.clone())
    }

    /// Aborts with [`Abort::Shutdown`] when shutdown begins: the app's tasks get it too
    /// ([`Running::start`]).
    pub(crate) fn signal(&self) -> &Signal {
        &self.stop
    }

    /// How many pieces of work are running.
    #[cfg(test)]
    pub(crate) fn running(&self) -> usize {
        self.running.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Waits until no work is running, or `until`; work still running then is left to end with
    /// the process, and logged.
    pub(crate) async fn wait(&self, until: tokio::time::Instant, grace: Duration) {
        let idle = async {
            loop {
                let notified = self.idle.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if self.running.load(std::sync::atomic::Ordering::Acquire) == 0 {
                    return;
                }
                notified.await;
            }
        };
        if tokio::time::timeout_at(until, idle).await.is_err() {
            let left = self.running.load(std::sync::atomic::Ordering::Acquire);
            tracing::warn!("corten: {left} piece(s) of Signal::finish work still running {grace:?} after shutdown began");
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        if self.0.running.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {
            self.0.idle.notify_waiters();
        }
    }
}

/// A task's future, which logs a panic with the task's name instead of tokio's anonymous one, and
/// a task that returns before shutdown began: one that could not start (its database out of
/// reach) or gave up, which would otherwise end without a trace.
struct Logged {
    name: &'static str,
    run: Pin<Box<dyn Future<Output = ()> + Send>>,
    /// The app's, which aborts when shutdown begins.
    signal: Signal,
}

impl Future for Logged {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let name = self.name;
        match std::panic::catch_unwind(AssertUnwindSafe(|| self.run.as_mut().poll(cx))) {
            Ok(Poll::Ready(())) => {
                if !self.signal.is_aborted() {
                    tracing::warn!("corten: task {name:?} returned before shutdown began");
                }
                Poll::Ready(())
            }
            Ok(Poll::Pending) => Poll::Pending,
            Err(panic) => {
                let message = panic_message(&*panic);
                tracing::error!("corten: task {name:?} panicked: {message}");
                Poll::Ready(())
            }
        }
    }
}

/// What a panic says, for the log.
pub(crate) fn panic_message(panic: &(dyn std::any::Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("a panic with no message")
}

#[cfg(all(test, feature = "log"))]
mod tests {
    use super::*;
    use crate::tests::{log_to, Lines};

    /// The log lines `run` writes.
    fn logged(run: impl FnOnce()) -> String {
        let lines = Lines(std::sync::Arc::default());
        {
            let _logging = log_to(&lines);
            run();
        }
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        text
    }

    /// A task that returns before shutdown began is logged with its name (it could not start,
    /// or gave up); one that returns once shutdown began, as it should, is not. Run through
    /// `Running`, so the tasks are given the signal shutdown aborts.
    #[test]
    fn a_task_that_returns_before_shutdown_is_logged_with_its_name() {
        let text = logged(|| {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
            runtime.block_on(async {
                let early = Task { name: "pricing worker", start: Box::new(|_| Box::pin(async {})) };
                let waits = Task {
                    name: "refresh",
                    start: Box::new(|signal: Signal| {
                        Box::pin(async move {
                            signal.aborted().await;
                        })
                    }),
                };
                let running = Running::start(vec![early, waits], Signal::default());
                tokio::task::yield_now().await;
                let grace = Duration::from_secs(5);
                running.finish(tokio::time::Instant::now() + grace, grace).await;
            });
        });
        assert!(text.contains("corten: task \"pricing worker\" returned before shutdown began"), "{text}");
        assert!(!text.contains("\"refresh\""), "{text}");
    }
}
