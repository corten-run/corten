//! The turns a listener's connections take at their step before HTTP ([`crate::serve_wrapped`]:
//! a TLS handshake), so a burst of new connections does not hold up the ones already serving
//! requests (`docs/design.md#choice-handshake-turns`).
//!
//! A TLS 1.3 handshake costs the server one poll of about a millisecond (the key exchange and
//! the signature); a request on an established connection costs tens of microseconds. Tokio runs
//! woken tasks in the order they woke, so when thousands of handshakes are ready at once, a
//! request that arrives then waits behind all of them.
//!
//! The policy, on signals the server already has (how many connections are in their step, when
//! the last step poll ended, how long it took, and how long a step then waited for its own):
//!
//! 1. A connection that is alone in its step is polled as it always was: no turn, no clock.
//! 2. Otherwise each poll of a step takes a turn first. A listener has one turn for each worker
//!    thread of the runtime its connections run on (a `per_core` worker has one), and a step
//!    waits for one in line, first come, first polled, without being runnable.
//! 3. A step polled sooner after the last step poll than that poll took yields to the runtime
//!    once, holding its turn: Tokio polls the IO driver and runs the tasks whose sockets are
//!    ready before it comes back to the step. So while steps follow one another, a worker runs
//!    one step's poll, then every connection with a request ready, then the next step's poll;
//!    with nothing else ready the yield returns at once, so the steps lose no time.
//! 4. Steps are not starved by a worker that always has requests ready. There the runtime takes
//!    longer to come back to a step than a step poll takes: the yield lasts as long as the tasks
//!    the worker runs before it polls the IO driver again, and a runtime with one thread queues a
//!    step that was handed its turn behind every task already waiting. A step that waited so
//!    lends the steps in line behind it as many more turns as step polls of the recent mean
//!    length fit in the time the others had, less its own, and a lent turn is taken once, with
//!    no yield. So the steps get about as long as the others did, in runs of at most
//!    [`LENDS_AT_MOST`] polls more.
//!
//! A turn is held for one poll and the yield before it, never while the step waits on its
//! client, so a client that stalls its handshake holds no turn.
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::task::Poll;
use std::time::Instant;

/// The most turns one step lends beyond the listener's own ([`Turns::lend`]): a bound on what a
/// mismeasured wait (a worker thread the system left off its CPU) can let through at once, and
/// on how long a run of step polls holds a worker whose other tasks each take long.
pub(crate) const LENDS_AT_MOST: u64 = 64;

thread_local! {
    /// The nanoseconds this thread has spent in step polls that took a turn. A yield's length
    /// less this count's growth over it is what the others had of the worker meanwhile: two
    /// turns can be on one worker, and the other's polls are not the others' time.
    static STEPPED: Cell<u64> = const { Cell::new(0) };
}

pub(crate) struct Turns {
    /// A permit is a turn: one for each worker thread, and those lent.
    free: tokio::sync::Semaphore,
    /// Turns lent and not yet taken: whoever takes a turn while one is lent keeps it for good,
    /// so the listener is back to its own turns once the lent ones are used.
    lent: AtomicUsize,
    /// The listener's own turns given back and not taken again yet. Whoever takes a turn next
    /// takes one of these before a lent one, so while lent turns are used, a step that follows
    /// one in a turn of the listener's own still gives way to the runtime as rule 3 has it, and
    /// counts what the others get meanwhile.
    handed: AtomicUsize,
    /// Connections in their step now.
    stepping: AtomicUsize,
    /// Steps in line for a turn now: no more turns are lent than there are steps to take them.
    waiting: AtomicUsize,
    /// What the times below count nanoseconds from.
    since: Instant,
    /// When the last poll in a turn ended.
    ended: AtomicU64,
    /// How long that poll took.
    took: AtomicU64,
    /// How long a poll in a turn takes: the mean of the recent ones, each an eighth of it.
    cost: AtomicU64,
    /// [`LENDS_AT_MOST`], or a test's own.
    lends_at_most: u64,
}

/// One more in `0` until this drops.
struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Relaxed);
        Self(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

impl Turns {
    /// Turns for a listener whose connections run on the current runtime.
    pub(crate) fn new() -> Self {
        let workers = tokio::runtime::Handle::try_current().map_or(1, |runtime| runtime.metrics().num_workers());
        Self::with(workers)
    }

    fn with(workers: usize) -> Self {
        Self {
            free: tokio::sync::Semaphore::new(workers.max(1)),
            lent: AtomicUsize::new(0),
            handed: AtomicUsize::new(0),
            stepping: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
            since: Instant::now(),
            ended: AtomicU64::new(0),
            took: AtomicU64::new(0),
            cost: AtomicU64::new(0),
            lends_at_most: LENDS_AT_MOST,
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.since.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    /// Whether a turn just taken is a lent one, which its taker keeps: one of the listener's own
    /// that was handed on is taken first.
    fn keeps(&self) -> bool {
        let take = |count: &AtomicUsize| count.fetch_update(Relaxed, Relaxed, |left| left.checked_sub(1)).is_ok();
        !take(&self.handed) && take(&self.lent)
    }

    /// Lends the steps in line the turns that fit in `others`, the nanoseconds a step waited
    /// while the worker ran other tasks, beyond the one that step takes.
    fn lend(&self, others: u64) {
        let cost = self.cost.load(Relaxed);
        if cost == 0 {
            return;
        }
        let waiting = u64::try_from(self.waiting.load(Relaxed)).unwrap_or(u64::MAX);
        let more = (others / cost).saturating_sub(1).min(self.lends_at_most).min(waiting) as usize;
        if more > 0 {
            self.lent.fetch_add(more, Relaxed);
            self.free.add_permits(more);
        }
    }

    /// `step` polled to its end, each poll in a turn unless the connection is alone in its step.
    pub(crate) async fn stepped<F: Future>(&self, mut step: Pin<&mut F>) -> F::Output {
        let _stepping = Counted::new(&self.stepping);
        loop {
            // In a scope of its own: the step's output (its error need not be `Send`) is not
            // kept across the wait below.
            {
                let polled = if self.stepping.load(Relaxed) == 1 {
                    std::future::poll_fn(|cx| Poll::Ready(step.as_mut().poll(cx))).await
                } else {
                    self.turn(step.as_mut()).await
                };
                if let Poll::Ready(done) = polled {
                    return done;
                }
            }
            // The step left the task's waker where it waits: back to the runtime until it fires.
            let mut woken = false;
            std::future::poll_fn(|_| if std::mem::replace(&mut woken, true) { Poll::Ready(()) } else { Poll::Pending }).await;
        }
    }

    /// One poll of `step` in a turn.
    async fn turn<F: Future>(&self, mut step: Pin<&mut F>) -> Poll<F::Output> {
        let (turn, mut waited) = match self.free.try_acquire() {
            Ok(turn) => (turn, false),
            Err(_) => {
                let _waiting = Counted::new(&self.waiting);
                (self.free.acquire().await.expect("the turns are never closed"), true)
            }
        };
        // A lent turn is taken for good, here and not after the poll, so a step that panics in
        // its poll leaves the listener no turn it did not have. It is the steps' share of a busy
        // worker's time already, so it waits for nothing.
        let turn = if self.keeps() {
            turn.forget();
            None
        } else {
            Some(turn)
        };
        let mut began = self.now();
        if turn.is_some() {
            // What the others have had since the last step poll: for a step handed its turn,
            // the time it then waited in the runtime's queue.
            let mut others = began.saturating_sub(self.ended.load(Relaxed));
            if others < self.took.load(Relaxed) {
                // The last step poll took longer than the others have had since: they go first.
                let stepped = STEPPED.get();
                tokio::task::yield_now().await;
                let resumed = self.now();
                others = others_in(resumed.saturating_sub(began), stepped, STEPPED.get());
                (began, waited) = (resumed, true);
            }
            if waited {
                self.lend(others);
            }
        }
        let polled = std::future::poll_fn(|cx| Poll::Ready(step.as_mut().poll(cx))).await;
        let ended = self.now();
        let (took, cost) = (ended.saturating_sub(began), self.cost.load(Relaxed));
        self.ended.store(ended, Relaxed);
        self.took.store(took, Relaxed);
        self.cost.store(if cost == 0 { took } else { cost - cost / 8 + took / 8 }, Relaxed);
        STEPPED.set(STEPPED.get().wrapping_add(took));
        if turn.is_some() {
            self.handed.fetch_add(1, Relaxed);
        }
        polled
    }
}

/// What the others had of a worker in a yield `waited` nanoseconds long: all of it but the step
/// polls the thread ran meanwhile, by its count before (`stepped`) and after (`now`). A step
/// that resumed on another thread reads another's count; the difference then takes the whole
/// wait away, or part of it, so it lends less, never more.
fn others_in(waited: u64, stepped: u64, now: u64) -> u64 {
    waited.saturating_sub(now.wrapping_sub(stepped))
}

/// Whether connections whose step is `F` on a listener's `Raw` IO take turns: every step but
/// [`crate::app::plain`], which is ready at once and has nothing to wait for.
pub(crate) fn taken<Raw: 'static, F: 'static>() -> bool {
    use std::any::TypeId;
    TypeId::of::<F>() != TypeId::of::<std::future::Ready<Result<(Raw, ()), std::convert::Infallible>>>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::Duration;

    type Order = Arc<std::sync::Mutex<Vec<usize>>>;

    /// What [`busy`] notes in an `Order`, where a step notes its name.
    const BUSY: usize = usize::MAX;

    /// Keeps the thread busy for `busy`, then gives way to the runtime once, still ready.
    async fn spin(busy: Duration) {
        let began = Instant::now();
        while began.elapsed() < busy {
            std::hint::spin_loop();
        }
        let mut woken = false;
        std::future::poll_fn(|cx| {
            if std::mem::replace(&mut woken, true) {
                return Poll::Ready(());
            }
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
    }

    /// A step of `polls` polls, each noting in `order` that `name` ran, keeping the thread busy
    /// for `busy` and waking itself.
    async fn step(name: usize, polls: usize, busy: Duration, order: Order) {
        for _ in 0..polls {
            order.lock().unwrap().push(name);
            spin(busy).await;
        }
    }

    /// A task that is always ready until `done`, as requests are on a worker with no time to
    /// spare: each poll notes [`BUSY`] in `order` and keeps the thread for `busy`.
    async fn busy(busy: Duration, order: Order, done: Arc<AtomicBool>) {
        while !done.load(Relaxed) {
            order.lock().unwrap().push(BUSY);
            spin(busy).await;
        }
    }

    /// The turns free, those lent, the steps in line and the connections in their step: with no
    /// connection in its step, the listener's own turns and nothing else.
    fn at_rest(turns: &Turns) -> (usize, usize, usize, usize) {
        (turns.free.available_permits(), turns.lent.load(Relaxed), turns.waiting.load(Relaxed), turns.stepping.load(Relaxed))
    }

    #[test]
    fn a_plain_listener_takes_no_turns() {
        type Plain = std::future::Ready<Result<(tokio::net::TcpStream, ()), std::convert::Infallible>>;
        assert!(!taken::<tokio::net::TcpStream, Plain>());
        assert!(taken::<tokio::net::TcpStream, std::future::Ready<Result<(tokio::net::TcpStream, u8), std::io::Error>>>());
    }

    /// A connection alone in its step takes no turn and reads no clock.
    #[tokio::test]
    async fn a_step_alone_is_polled_as_without_turns() {
        let turns = Turns::with(1);
        let order = Order::default();
        turns.stepped(std::pin::pin!(step(7, 3, Duration::ZERO, order.clone()))).await;
        assert_eq!(*order.lock().unwrap(), [7, 7, 7]);
        assert_eq!((turns.ended.load(Relaxed), turns.cost.load(Relaxed)), (0, 0));
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }

    /// While steps follow one another on a worker, a task that becomes ready runs after at most
    /// the step poll under way and one more, not behind every step that was ready before it.
    #[tokio::test]
    async fn a_ready_task_runs_between_contending_steps() {
        // Without lent turns, which a test thread the system leaves off its CPU would earn.
        let turns = Arc::new(Turns { lends_at_most: 0, ..Turns::with(1) });
        let order = Order::default();
        let mut steps = tokio::task::JoinSet::new();
        for name in 0..24 {
            let (turns, order) = (turns.clone(), order.clone());
            steps.spawn(async move { turns.stepped(std::pin::pin!(step(name, 2, Duration::from_millis(2), order))).await });
        }
        // Let the steps start, then have a task woken as a request on an established connection
        // wakes one, several times over.
        let mut worst = 0;
        for _ in 0..8 {
            tokio::task::yield_now().await;
            let before = order.lock().unwrap().len();
            let order = order.clone();
            let seen = tokio::spawn(async move { order.lock().unwrap().len() }).await.unwrap();
            worst = worst.max(seen - before);
        }
        while steps.join_next().await.is_some() {}
        assert_eq!(order.lock().unwrap().len(), 48);
        assert!(worst <= 2, "a ready task ran after {worst} more step polls");
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }

    /// On a worker that always has another task ready, a yield lasts as long as the runtime runs
    /// that task before it polls the IO driver again. The step that waited through it lends
    /// turns for that long, so the steps are polled in runs, not one poll a yield.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn steps_on_a_busy_worker_are_polled_in_runs() {
        let turns = Arc::new(Turns::with(1));
        let (order, done) = (Order::default(), Arc::new(AtomicBool::new(false)));
        let others = tokio::spawn(busy(Duration::from_micros(500), order.clone(), done.clone()));
        let mut steps = tokio::task::JoinSet::new();
        for name in 0..40 {
            let (turns, order) = (turns.clone(), order.clone());
            steps.spawn(async move { turns.stepped(std::pin::pin!(step(name, 2, Duration::from_millis(1), order))).await });
        }
        while steps.join_next().await.is_some() {}
        done.store(true, Relaxed);
        others.await.unwrap();
        let order = order.lock().unwrap();
        let (polls, others) = (order.iter().filter(|&&name| name != BUSY).count(), order.len());
        let run = order.split(|&name| name == BUSY).map(<[usize]>::len).max().unwrap();
        // The first two steps are polled one after the other before any has to wait, so a run
        // of two shows no lent turn.
        assert!(run >= 4, "the longest run of step polls was {run}, of {polls} among {others}");
        assert_eq!(polls, 80);
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }

    /// Turns are lent for the time the others had beyond one step poll, to the steps in line and
    /// no more of them, and each lent turn is kept by whoever takes it, so the listener returns
    /// to its own.
    #[tokio::test]
    async fn steps_are_lent_turns_for_the_time_others_took() {
        let turns = Arc::new(Turns::with(1));
        turns.lend(5_000_000);
        assert_eq!(at_rest(&turns), (1, 0, 0, 0), "no step poll has been timed yet");
        turns.cost.store(1_000_000, Relaxed);
        turns.lend(5_000_000);
        assert_eq!(at_rest(&turns), (1, 0, 0, 0), "no step is in line");
        turns.waiting.store(8, Relaxed);
        turns.lend(1_900_000);
        assert_eq!(at_rest(&turns), (1, 0, 8, 0), "the others had less than two step polls take");
        turns.lend(5_000_000);
        assert_eq!(at_rest(&turns), (5, 4, 8, 0));
        // Not alone in its step, so each takes a turn.
        turns.waiting.store(0, Relaxed);
        turns.stepping.fetch_add(1, Relaxed);
        // One of the listener's own turns that a step gave back is taken before a lent one, and
        // given back again.
        turns.handed.store(1, Relaxed);
        turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        assert_eq!((at_rest(&turns), turns.handed.swap(0, Relaxed)), ((5, 4, 0, 1), 1));
        for _ in 0..3 {
            turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        }
        assert_eq!(at_rest(&turns), (2, 1, 0, 1));
        // A step that panics in a lent turn has taken it all the same.
        let panics = turns.clone();
        let step = async move { panics.stepped(std::pin::pin!(async { panic!("the step's own") })).await };
        assert!(tokio::spawn(step).await.unwrap_err().is_panic());
        assert_eq!(at_rest(&turns), (1, 0, 0, 1));
        turns.waiting.store(3, Relaxed);
        turns.lend(u64::MAX);
        assert_eq!(turns.lent.load(Relaxed), 3);
        turns.waiting.store(1_000, Relaxed);
        turns.lend(u64::MAX);
        assert_eq!(turns.lent.load(Relaxed), 3 + LENDS_AT_MOST as usize);
    }

    /// A yield's length counts as the others' time less the step polls its thread ran meanwhile.
    #[test]
    fn step_polls_in_a_yield_are_not_the_others_time() {
        assert_eq!(others_in(5_000, 10, 10), 5_000);
        assert_eq!(others_in(5_000, 10, 2_010), 3_000);
        assert_eq!(others_in(5_000, 10, 9_010), 0);
        // Resumed on a thread whose count is lower.
        assert_eq!(others_in(5_000, 10, 7), 0);
    }

    /// A step dropped while it waits in line, or in the yield it holds its turn through, gives
    /// its place and its turn back.
    #[tokio::test]
    async fn a_dropped_step_leaves_the_turns_whole() {
        let turns = Arc::new(Turns { lends_at_most: 0, ..Turns::with(1) });
        let mut steps = tokio::task::JoinSet::new();
        for name in 0..6 {
            let turns = turns.clone();
            steps.spawn(
                async move { turns.stepped(std::pin::pin!(step(name, 2, Duration::from_millis(1), Order::default()))).await },
            );
        }
        // One pass: the first is polled alone, the second in a turn, the third yields holding
        // its turn and the others wait in line behind it.
        tokio::task::yield_now().await;
        assert!(turns.waiting.load(Relaxed) > 0 && turns.free.available_permits() == 0, "{:?}", at_rest(&turns));
        steps.shutdown().await;
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }
}
