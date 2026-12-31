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
    /// The stop again for each thread that asked for it ([`Finishing::stop_here`]), told by
    /// [`Finishing::tell_threads`]. That of a thread that let it go stays here until the list
    /// is next full, or the server stops or is dropped.
    threads: std::sync::Mutex<Vec<crate::signal::WeakSignal>>,
}

/// One piece of work [`Finishing`] counts, until it is dropped.
pub(crate) struct Counted(std::sync::Arc<Finishing>);

/// The number of a server that is serving, which each of its connections carries beside its
/// peer and lends to the thread while it polls a request (`crate::client::WithPeer`): two
/// bytes that fill padding wherever the peer is kept, so no request is larger for them and
/// none reads them. What asks for the server reads the number and looks it up ([`SERVERS`]):
/// the work a handler finishes and a kept page made again. A live stream or a feed's open
/// stream reads it as it is made, and looks it up only where its thread keeps no stop of that
/// server's ([`Finishing::stop_here`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Serves([u8; 2]);

impl Serves {
    /// No server: a connection of a tower service's or of a server whose stop is the process's
    /// drain, a test's call, a request on another task.
    pub(crate) const NONE: Serves = Serves([0; 2]);

    /// The numbers there are: 32,767. A server that would start while each of them is held
    /// does not ([`Serving::begin`]).
    const MOST: usize = (u16::MAX as usize - 1) / 2;

    fn of(at: usize, alone: bool) -> Serves {
        Serves((((at as u16 + 1) << 1) | u16::from(alone)).to_ne_bytes())
    }

    fn at(self) -> Option<usize> {
        (u16::from_ne_bytes(self.0) >> 1).checked_sub(1).map(usize::from)
    }

    /// Its server was given a router alone, so the work its handlers finish is the server's.
    pub(crate) fn alone(self) -> bool {
        u16::from_ne_bytes(self.0) & 1 == 1
    }
}

/// Holds a number: no other server is given it while one of these is left. The server has one
/// while it serves, and the channel its connections hear its stop on has one
/// (`crate::app::Stop`), which lasts until the last of them has let the channel go.
pub(crate) type Holds = std::sync::Arc<()>;

/// A number that was given: the work of the server it was given to, while that server serves,
/// and whether anything holds it.
struct Place {
    work: Option<std::sync::Arc<Finishing>>,
    held: std::sync::Weak<()>,
}

/// The servers with a stop of their own, each at its number (a server whose stop is the
/// process's drain takes none, [`Serving::unnumbered`]). Locked to write as such a server
/// starts and returns, and to read by what looks its server up ([`Serves`]); no request that
/// asks for none comes here, and none under a server without a number.
///
/// A connection can be polled after its server is gone, still carrying the number: once more
/// when the serving future is dropped (in a `select!`, say), and on a per-core worker that was
/// blocked until after the server stopped waiting for it. Given to the next server by then, the
/// number would count the work such a request finishes with a server that never accepted it,
/// which would wait for it, and end its live stream at that server's stop. So a server that has
/// returned leaves its place without work, where such a request finds no server and counts with
/// its app, and the place is given again only once nothing holds the number ([`Holds`]). The
/// table is as long as the most numbers that were ever held at once.
struct Servers {
    places: std::sync::RwLock<Vec<Place>>,
    most: usize,
}

static SERVERS: Servers = Servers::new(Serves::MOST);

/// Counts the servers that returned, so a stop a thread keeps ([`STOPS`]) is known to be of a
/// server that still has its number: a number is given again only after its server returned.
/// Read as a stream is made and written as a server returns, on a cache line of its own, so
/// workers that read it do not wait for each other.
static RETURNED: Returned = Returned(std::sync::atomic::AtomicU64::new(0));

#[repr(align(128))]
struct Returned(std::sync::atomic::AtomicU64);

impl Returned {
    fn now(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }

    fn add(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

/// The stops a thread was given, each at its server's place ([`Serves::at`]).
type Stops = Vec<Option<Signal>>;

std::thread_local! {
    /// This thread's own copies of the stops of the servers whose requests it polled
    /// ([`Finishing::stop_here`]), with [`RETURNED`] as it was when they were looked up. A
    /// thread lets go of those of servers that returned when it next asks for a stop.
    static STOPS: std::cell::RefCell<(u64, Stops)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

#[cfg(test)]
std::thread_local! {
    /// A table of a test's own ([`SmallTable`]), in place of the process's.
    static TABLE: std::cell::Cell<Option<&'static Servers>> = const { std::cell::Cell::new(None) };
}

/// Gives the thread it is made on a table of few numbers until it is dropped, so a test can
/// have every number held. For a test whose servers and connections all run on its own thread.
#[cfg(test)]
pub(crate) struct SmallTable(());

#[cfg(test)]
impl SmallTable {
    pub(crate) fn of(most: usize) -> SmallTable {
        TABLE.set(Some(Box::leak(Box::new(Servers::new(most)))));
        // The same numbers are other servers' in this table.
        RETURNED.add();
        SmallTable(())
    }
}

#[cfg(test)]
impl Drop for SmallTable {
    fn drop(&mut self) {
        TABLE.set(None);
        RETURNED.add();
    }
}

impl Servers {
    const fn new(most: usize) -> Servers {
        Servers { places: std::sync::RwLock::new(Vec::new()), most }
    }

    /// The process's.
    fn here() -> &'static Servers {
        #[cfg(test)]
        if let Some(table) = TABLE.get() {
            return table;
        }
        &SERVERS
    }

    /// The lowest place nothing holds, for `work`: none while each of the most there may be is
    /// held.
    fn place(&self, work: &std::sync::Arc<Finishing>) -> Option<(usize, Holds)> {
        let mut places = self.places.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        let free = places.iter().position(|place| place.held.strong_count() == 0);
        let at = free.or_else(|| (places.len() < self.most).then_some(places.len()))?;
        let holds = Holds::default();
        let place = Place { work: Some(work.clone()), held: std::sync::Arc::downgrade(&holds) };
        match places.get_mut(at) {
            Some(free) => *free = place,
            None => places.push(place),
        }
        Some((at, holds))
    }

    /// What `read` finds at the place of the server with this number.
    fn at<T>(&self, server: Serves, read: impl FnOnce(&Place) -> Option<T>) -> Option<T> {
        let at = server.at()?;
        read(self.places.read().unwrap_or_else(std::sync::PoisonError::into_inner).get(at)?)
    }
}

/// A server while it serves: what asks by its number finds its work until this is dropped.
pub(crate) struct Serving {
    number: Serves,
    table: &'static Servers,
    _holds: Option<Holds>,
}

impl Serving {
    /// Gives a starting server its number, for `work`: what it tells of its stop and waits for.
    /// `alone`: it was given a router without its app, which another server may serve as well,
    /// so the work its handlers finish is counted here and not with the app's. An error while
    /// every number is held: a server without one could not tell its requests of its stop.
    pub(crate) fn begin(work: &std::sync::Arc<Finishing>, alone: bool) -> std::io::Result<Serving> {
        let table = Servers::here();
        let Some((at, holds)) = table.place(work) else {
            return Err(std::io::Error::other(format!(
                "corten: {} servers with a stop of their own serve in this process or still have a connection open, the most there may be",
                table.most
            )));
        };
        Ok(Serving { number: Serves::of(at, alone), table, _holds: Some(holds) })
    }

    /// A server that takes no number: its stop is the process's drain, which what would ask
    /// for its stop hears already (`crate::app::Started`, `drains`). Its requests ask as those
    /// of no server do, without the table.
    pub(crate) fn unnumbered() -> Serving {
        Serving { number: Serves::NONE, table: &SERVERS, _holds: None }
    }

    pub(crate) fn number(&self) -> Serves {
        self.number
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(at) = self.number.at() {
            // The number is still held here, so the place is still this server's.
            let mut places = self.table.places.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            places[at].work = None;
            // Under the lock, so before the number can be given again: no thread takes this
            // server's stop for the next one's.
            RETURNED.add();
        }
    }
}

/// The work of the server with this number, while it serves.
fn serving(server: Serves) -> Option<std::sync::Arc<Finishing>> {
    Servers::here().at(server, |place| place.work.clone())
}

/// Holds the number of a server that is serving, for what its connections have
/// (`crate::app::Stop`): nothing where the server has no number.
pub(crate) fn hold(server: Serves) -> Option<Holds> {
    Servers::here().at(server, |place| place.held.upgrade())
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
    ///
    /// It is this thread's own copy. Every live stream and open feed waits for its server's stop,
    /// and asking the table and registering with one signal that all workers share made them wait
    /// for each other's cache lines, more with each worker (docs/design.md#choice-axum-router has
    /// the readings). So a thread asks the table once for each server, and again after a server has
    /// returned; every other stream reads what its thread keeps.
    pub(crate) fn stop_here() -> Option<Signal> {
        let server = crate::client::server();
        let at = server.at()?;
        let now = RETURNED.now();
        // The thread's store is gone as the thread ends: the stop is asked for each time then.
        let kept = STOPS.try_with(|stops| {
            let mut stops = stops.borrow_mut();
            if stops.0 != now {
                *stops = (now, Vec::new());
            }
            if let Some(Some(stop)) = stops.1.get(at) {
                return Some(stop.clone());
            }
            let stop = serving(server)?.for_thread();
            if stops.1.len() <= at {
                stops.1.resize(at + 1, None);
            }
            stops.1[at] = Some(stop.clone());
            Some(stop)
        });
        kept.unwrap_or_else(|_| serving(server).map(|work| work.for_thread()))
    }

    /// A copy of the stop, for one thread's streams: aborted by [`Finishing::tell_threads`], or
    /// already where the stop has begun. Not tied to the request whose handler asks first, which
    /// it outlasts ([`Signal::untied`]).
    #[cold]
    fn for_thread(&self) -> Signal {
        let stop = Signal::untied();
        let mut threads = self.threads.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Those of threads that ended, looked at only as the list would grow.
        if threads.len() == threads.capacity() {
            threads.retain(crate::signal::WeakSignal::is_held);
        }
        threads.push(stop.downgrade());
        // Under the lock, which `tell_threads` takes after the stop began: one of the two sees
        // the other.
        if self.stop.is_aborted() {
            stop.abort(Abort::Shutdown);
        }
        stop
    }

    /// Tells each thread's copy of the stop that it began. After [`Running::stop`].
    pub(crate) fn tell_threads(&self) {
        let threads = std::mem::take(&mut *self.threads.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        for stop in threads.iter().filter_map(crate::signal::WeakSignal::upgrade) {
            stop.abort(Abort::Shutdown);
        }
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
    /// the process, and logged. The bound is a thread's, made only where work is running: the
    /// caller's runtime may have no clock (tokio's `enable_io()` alone), where making a timer
    /// of tokio's panics. Where that thread cannot start, a timer on this runtime is the bound;
    /// without a clock there is none then, and the wait is for the work, which was told to stop.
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
        let late = async {
            let here = [tokio::runtime::Handle::current()];
            crate::app::worker_drain_timeout(until.into_std(), &here, std::thread::Builder::spawn).await;
        };
        tokio::select! {
            // Looked at first, so a server with no work running makes no thread.
            biased;
            () = idle => {}
            () = late => {
                let left = self.running.load(std::sync::atomic::Ordering::Acquire);
                tracing::warn!("corten: {left} piece(s) of Signal::finish work still running {grace:?} after shutdown began");
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "log")]
    use crate::tests::{log_to, Lines};

    /// The log lines `run` writes.
    #[cfg(feature = "log")]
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
    #[cfg(feature = "log")]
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

    /// A server's number is no other server's while something holds it: a connection that
    /// outlived its server finds no work by it, and a server that would need it does not start.
    /// Once the last holder is gone it is given again.
    #[test]
    fn a_servers_number_is_given_again_only_once_nothing_holds_it() {
        let _table = SmallTable::of(2);
        let work = std::sync::Arc::<Finishing>::default();
        let first = Serving::begin(&std::sync::Arc::default(), true).unwrap();
        let number = first.number();
        let connection = hold(number).expect("a serving server's number can be held");
        assert!(serving(number).is_some());
        drop(first);
        assert!(serving(number).is_none(), "a server that returned has no work to count with");
        let second = Serving::begin(&work, true).unwrap();
        assert_ne!(second.number().at(), number.at());
        assert!(std::sync::Arc::ptr_eq(&serving(second.number()).unwrap(), &work));
        let refused = Serving::begin(&work, true).err().expect("each number is held");
        assert!(refused.to_string().contains("2 servers with a stop of their own"), "{refused}");
        drop(connection);
        let third = Serving::begin(&work, false).unwrap();
        assert_eq!(third.number().at(), number.at());
        assert!(std::sync::Arc::ptr_eq(&serving(third.number()).unwrap(), &work));
        assert!(hold(Serves::NONE).is_none() && serving(Serves::NONE).is_none());
    }

    /// What a stream made on this thread, in a request of the server with this number, waits for.
    fn stop_for(number: Serves) -> Option<Signal> {
        let peer = crate::client::Accepted { peer: crate::client::Peer::Unknown, server: number };
        let mut asked = std::pin::pin!(crate::client::WithPeer::new(peer, None, async { Finishing::stop_here() }));
        match asked.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())) {
            Poll::Ready(stop) => stop,
            Poll::Pending => unreachable!("nothing to wait for"),
        }
    }

    /// Each thread has a stop of its own for a server, one for all its streams, and each hears
    /// that server's stop alone, also where it asks once the stop has begun.
    #[test]
    fn each_thread_has_its_own_copy_of_a_servers_stop() {
        let (work, other) = (std::sync::Arc::<Finishing>::default(), std::sync::Arc::<Finishing>::default());
        let (serving, others) = (Serving::begin(&work, true).unwrap(), Serving::begin(&other, true).unwrap());
        let number = serving.number();
        // Another test's server may return between the two, and this thread asks again then.
        let (first, again) = loop {
            let before = RETURNED.now();
            let asked = (stop_for(number).unwrap(), stop_for(number).unwrap());
            if RETURNED.now() == before {
                break asked;
            }
        };
        assert!(first.is(&again), "one for all of a thread's streams");
        let there = std::thread::spawn(move || stop_for(number).unwrap()).join().unwrap();
        assert!(!first.is(&there) && !first.is(&work.stop) && !there.is(&work.stop), "each thread's own");
        let beside = stop_for(others.number()).unwrap();
        assert!([&first, &again, &there, &beside].iter().all(|stop| !stop.is_aborted()));
        work.stop.abort(Abort::Shutdown);
        let between = std::thread::spawn(move || stop_for(number).unwrap()).join().unwrap();
        assert_eq!(between.reason(), Some(Abort::Shutdown), "asked after the stop began, before the threads are told");
        work.tell_threads();
        for stop in [&first, &again, &there] {
            assert_eq!(stop.reason(), Some(Abort::Shutdown));
        }
        let late = std::thread::spawn(move || stop_for(number).unwrap()).join().unwrap();
        assert_eq!(late.reason(), Some(Abort::Shutdown), "asked after the threads were told");
        assert!(!beside.is_aborted(), "another server's");
        assert!(stop_for(Serves::NONE).is_none());
    }

    /// What a thread keeps is of the servers that serve now: a server that returned gives no
    /// stop, and the next one with its number gives its own and not the one before's.
    #[test]
    fn a_thread_keeps_no_stop_of_a_server_that_returned() {
        let _table = SmallTable::of(1);
        let first = std::sync::Arc::<Finishing>::default();
        let serving = Serving::begin(&first, true).unwrap();
        let number = serving.number();
        let kept = stop_for(number).unwrap();
        first.stop.abort(Abort::Shutdown);
        first.tell_threads();
        assert!(kept.is_aborted());
        drop(serving);
        assert!(stop_for(number).is_none(), "its server returned");
        let next = Serving::begin(&std::sync::Arc::default(), true).unwrap();
        assert_eq!(next.number(), number);
        assert!(!stop_for(number).unwrap().is_aborted(), "the next server's own");
    }

    /// A server does not collect the copies of threads that ended, and keeps that of one that
    /// has not.
    #[test]
    fn a_server_lets_go_of_the_stops_of_threads_that_ended() {
        let work = std::sync::Arc::<Finishing>::default();
        let serving = Serving::begin(&work, true).unwrap();
        let number = serving.number();
        let here = stop_for(number).unwrap();
        for _ in 0..100 {
            std::thread::spawn(move || assert!(stop_for(number).is_some())).join().unwrap();
        }
        let kept = work.threads.lock().unwrap().len();
        assert!((1..16).contains(&kept), "{kept} kept after 100 threads ended");
        work.stop.abort(Abort::Shutdown);
        work.tell_threads();
        assert!(here.is_aborted());
    }

    /// A thread's copy is not tied to the request whose handler asked for it first: it outlasts
    /// that request, and nothing marked on it is the request's.
    #[test]
    fn a_threads_stop_is_not_tied_to_the_request_that_asked_first() {
        let serving = Serving::begin(&std::sync::Arc::default(), true).unwrap();
        let stages = Signal::untied();
        let custody = crate::signal::Custody::start(&stages);
        let stop = stop_for(serving.number()).unwrap();
        drop(custody);
        stop.mark_personal();
        stages.gather();
        assert!(!stages.is_personal());
    }

    /// Threads that ask while other servers start and return, and while their own server's stop
    /// begins, hear that stop on every copy they were given, and none before it.
    #[test]
    fn every_copy_hears_the_stop_whenever_it_was_asked_for() {
        for _ in 0..50 {
            let work = std::sync::Arc::<Finishing>::default();
            let serving = Serving::begin(&work, true).unwrap();
            let (number, told) = (serving.number(), std::sync::atomic::AtomicBool::new(false));
            // So each thread asks while the servers below come and go, and not only after.
            let ready = std::sync::Barrier::new(5);
            std::thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| {
                        ready.wait();
                        let mut stops = vec![stop_for(number).unwrap()];
                        while !told.load(std::sync::atomic::Ordering::Acquire) {
                            let stop = stop_for(number).unwrap();
                            assert!(!stop.is_aborted() || work.stop.is_aborted(), "before its server's stop");
                            if !stops.iter().any(|kept| kept.is(&stop)) {
                                stops.push(stop);
                            }
                        }
                        assert!(stops.iter().all(Signal::is_aborted), "a copy that was not told");
                    });
                }
                ready.wait();
                for _ in 0..20 {
                    drop(Serving::begin(&std::sync::Arc::default(), true).unwrap());
                }
                work.stop.abort(Abort::Shutdown);
                work.tell_threads();
                told.store(true, std::sync::atomic::Ordering::Release);
            });
        }
    }
}
