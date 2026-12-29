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
/// the work a handler finishes, a kept page made again, and a live stream or a feed's open
/// stream as it is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Serves([u8; 2]);

impl Serves {
    /// No server: a connection of a tower service's or of a server whose stop is the process's
    /// drain, a test's call, a request on another task.
    pub(crate) const NONE: Serves = Serves([0; 2]);

    /// The numbers there are: 32,767. A server that starts while that many serve has no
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

/// The work of each server serving now that has a stop of its own, at its number (a server
/// whose stop is the process's drain takes none, [`Serving::unnumbered`]). Locked to write as
/// such a server starts and returns, and to read by what asks for its server; no request that
/// asks for none comes here, and none under a server without a number.
///
/// A number is not given twice while one never given is left. A connection can be polled
/// after its server is gone, still carrying the number: once more when the serving future
/// is dropped (in a `select!`, say), and on a per-core worker that was blocked until after
/// the server stopped waiting for it. Given to the next server, the number would count the
/// work such a request finishes with a server that never accepted it, which would wait for
/// it, and end its live stream at that server's stop. So a server that has returned leaves
/// its place empty, where such a request finds no server and counts with its app, and the
/// table grows by a place for each server started (eight bytes). Only a process that has
/// started 32,767 servers gives a place again, the lowest that is free: from then on a
/// request that outlived its server can be counted with a later one.
static SERVERS: std::sync::RwLock<Vec<Option<std::sync::Arc<Finishing>>>> = std::sync::RwLock::new(Vec::new());

/// A server while it serves: its number is its own until this is dropped.
pub(crate) struct Serving(Serves);

impl Serving {
    /// Gives a starting server its number, for `work`: what it tells of its stop and waits for.
    /// `alone`: it was given a router without its app, which another server may serve as well,
    /// so the work its handlers finish is counted here and not with the app's.
    pub(crate) fn begin(work: &std::sync::Arc<Finishing>, alone: bool) -> Serving {
        let mut servers = SERVERS.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        Serving(Self::place(&mut servers, work, Serves::MOST).map_or(Serves::NONE, |at| Serves::of(at, alone)))
    }

    /// A place for `work` in `table`: one never given while fewer than `most` were, then the
    /// lowest that is free, and none while `most` serve.
    fn place(table: &mut Vec<Option<std::sync::Arc<Finishing>>>, work: &std::sync::Arc<Finishing>, most: usize) -> Option<usize> {
        if table.len() < most {
            table.push(Some(work.clone()));
            return Some(table.len() - 1);
        }
        let at = table.iter().position(Option::is_none)?;
        table[at] = Some(work.clone());
        Some(at)
    }

    /// A server that takes no number: its stop is the process's drain, which what would ask
    /// for its stop hears already (`crate::app::Started`, `drains`). Its requests ask as those
    /// of no server do, without the table.
    pub(crate) fn unnumbered() -> Serving {
        Serving(Serves::NONE)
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
    /// thread: none for a tower service's server, for a server whose stop is the process's
    /// drain (`serve` and its three kin, which take no number), or on another task.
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

    /// A server's number is not the next server's: a request that outlived its server finds
    /// none by it, and is not counted with, or stopped by, a server that never accepted it.
    #[test]
    fn a_servers_number_is_not_given_to_the_server_after_it() {
        let first = Serving::begin(&std::sync::Arc::default(), true);
        let number = first.number();
        assert!(serving(number).is_some());
        drop(first);
        let work = std::sync::Arc::<Finishing>::default();
        let second = Serving::begin(&work, true);
        assert_ne!(second.number(), number);
        assert!(serving(number).is_none(), "the place of a server that returned stays empty");
        assert!(std::sync::Arc::ptr_eq(&serving(second.number()).unwrap(), &work));
    }

    /// Once every number was given, the lowest free place is given again, and none while all
    /// serve.
    #[test]
    fn a_place_is_given_again_only_once_every_number_was_given() {
        let work = std::sync::Arc::<Finishing>::default();
        let mut servers = Vec::new();
        let place = |servers: &mut Vec<_>| Serving::place(servers, &work, 3);
        assert_eq!([place(&mut servers), place(&mut servers)], [Some(0), Some(1)]);
        servers[0] = None;
        assert_eq!(place(&mut servers), Some(2), "a place never given, before the free one");
        assert_eq!(place(&mut servers), Some(0), "every number was given: the free place");
        assert_eq!(place(&mut servers), None, "all serve");
        servers[1] = None;
        servers[2] = None;
        assert_eq!(place(&mut servers), Some(1), "the lowest that is free");
    }
}
