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
//!    once, holding its turn: Tokio polls the I/O driver, which makes the tasks whose sockets
//!    are ready runnable, before it comes back to the step. So while steps follow one another, a
//!    worker runs the connections that have a request ready between two step polls (on Tokio's
//!    default runtime after one of the two, since the step that yielded is polled first); with
//!    nothing else ready the yield returns at once, so the steps lose no time.
//! 4. Steps are not starved by a worker that always has requests ready. There the runtime takes
//!    longer to come back to a step than a step poll takes: the yield lasts as long as the tasks
//!    the worker runs before it polls the I/O driver again, and a runtime with one thread queues
//!    a step that was handed its turn behind every task already waiting. The steps are owed the
//!    time a step's poll waited for its thread once it was asked for (by what the step waited
//!    on, by the turn it was handed, or by its yield), each stretch between two step polls on a
//!    thread once, at most [`OWED_AT_MOST`]; each poll in a turn takes its length off what is
//!    owed. While a poll of the recent mean length is owed, a step takes its turn without the
//!    yield, and the steps in line are lent as many more turns as such polls are owed, so a
//!    worker polls several steps in one pass over its tasks; a lent turn is taken once, without
//!    the yield. So the steps get about as long as the others took, in runs of about what is
//!    owed, and a thread with nothing else to run owes them nothing.
//!
//! A turn is held for one poll and the yield before it, never while the step waits on its
//! client, so a client that stalls its handshake holds no turn.
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Instant;

/// The most time the steps are owed at once, in nanoseconds: about how long a run of step polls
/// holds a worker that was busy with other tasks, before a step yields to them again. What is
/// owed also lapses when no poll in a turn has ended for this long: it was for a burst that is
/// over.
pub(crate) const OWED_AT_MOST: u64 = 10_000_000;

/// The most turns lent and not yet taken: how many steps beyond the listener's own turns can be
/// runnable at once, and so how far a run overruns what is owed when its polls take longer than
/// the mean the turns were counted by.
pub(crate) const LENDS_AT_MOST: usize = 64;

thread_local! {
    /// When this thread's last poll in a turn ended. What the thread ran while a step's poll
    /// waited is counted from here, so each stretch between two step polls is counted once, by
    /// the step polled at its end, and no step's poll is counted as the others' time.
    static ENDED: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) struct Turns {
    /// A permit is a turn: one for each worker thread, and those lent.
    free: tokio::sync::Semaphore,
    /// Turns lent and not yet taken: whoever takes a turn while one is lent keeps it for good,
    /// so the listener is back to its own turns once the lent ones are used.
    lent: AtomicUsize,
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
    /// The nanoseconds the steps are owed: what workers gave other tasks while a step waited,
    /// less what the polls in a turn since took.
    owed: AtomicU64,
    /// [`OWED_AT_MOST`], or a test's own.
    owes_at_most: u64,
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
            stepping: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
            since: Instant::now(),
            ended: AtomicU64::new(0),
            took: AtomicU64::new(0),
            cost: AtomicU64::new(0),
            owed: AtomicU64::new(0),
            owes_at_most: OWED_AT_MOST,
        }
    }

    /// `at` in nanoseconds since these turns were made.
    fn at(&self, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.since).as_nanos()).unwrap_or(u64::MAX)
    }

    /// Whether a turn just taken is a lent one, which its taker keeps.
    fn keeps(&self) -> bool {
        let mut lent = self.lent.load(Relaxed);
        while lent > 0 {
            match self.lent.compare_exchange_weak(lent, lent - 1, Relaxed, Relaxed) {
                Ok(_) => return true,
                Err(now) => lent = now,
            }
        }
        false
    }

    /// What the steps are owed once `next` has changed it.
    fn owed(&self, next: impl Fn(u64) -> u64) -> u64 {
        let mut owed = self.owed.load(Relaxed);
        loop {
            let then = next(owed);
            match self.owed.compare_exchange_weak(owed, then, Relaxed, Relaxed) {
                Ok(_) => return then,
                Err(now) => owed = now,
            }
        }
    }

    /// Owes the steps `others` more nanoseconds, the time a worker gave other tasks while a step
    /// waited, and lends the steps in line a turn for each poll of the mean length that is owed
    /// beyond the poll about to begin and the turns already lent.
    fn owe(&self, others: u64) {
        let owed = self.owed(|owed| owed.saturating_add(others).min(self.owes_at_most));
        let cost = self.cost.load(Relaxed);
        if cost == 0 {
            return;
        }
        let fit = usize::try_from(owed / cost).unwrap_or(usize::MAX).min(LENDS_AT_MOST);
        // A step that was lent a turn is in line until it is polled, so those are not waiting
        // for another.
        let lent = self.lent.load(Relaxed);
        let lend = fit.saturating_sub(lent + 1).min(self.waiting.load(Relaxed).saturating_sub(lent));
        if lend > 0 {
            self.lent.fetch_add(lend, Relaxed);
            self.free.add_permits(lend);
        }
    }

    /// Takes back the turns lent that no step was in line to take (one handed a turn of the
    /// listener's own is in line until it is polled, and was counted as waiting for one).
    ///
    /// Known, and left as measured: a turn free here may be one of the listener's own (another
    /// worker's, on a runtime with several) while a lent one has been handed to a step that is
    /// not polled yet. The own one is then taken back in the lent one's place, and that step
    /// takes its turn as one of the listener's own, so it may yield first (rule 3). The turns
    /// still add up, and a run of step polls is then shorter than rule 4 describes.
    fn take_back(&self) {
        let lent = self.lent.load(Relaxed);
        if lent > 0 {
            for _ in 0..self.free.forget_permits(lent) {
                // One taken meanwhile was the lent one, so this was the listener's own.
                if !self.keeps() {
                    self.free.add_permits(1);
                }
            }
        }
    }

    /// `step` polled to its end, each poll in a turn unless the connection is alone in its step.
    pub(crate) async fn stepped<F: Future>(&self, mut step: Pin<&mut F>) -> F::Output {
        let _stepping = Counted::new(&self.stepping);
        let mut asked: Option<Arc<Asked>> = None;
        loop {
            // In a scope of its own: the step's output (its error need not be `Send`) is not
            // kept across the wait below.
            {
                let polled = if self.stepping.load(Relaxed) == 1 {
                    std::future::poll_fn(|cx| Poll::Ready(step.as_mut().poll(cx))).await
                } else {
                    let task = std::future::poll_fn(|cx| Poll::Ready(cx.waker().clone())).await;
                    let asked = match &asked {
                        Some(asked) if asked.task.will_wake(&task) => asked,
                        _ => asked.insert(Arc::new(Asked { task, since: self.since, at: AtomicU64::new(0) })),
                    };
                    self.turn(step.as_mut(), asked).await
                };
                if let Poll::Ready(done) = polled {
                    return done;
                }
            }
            // The step left a waker where it waits: back to the runtime until it fires.
            let mut woken = false;
            std::future::poll_fn(|_| if std::mem::replace(&mut woken, true) { Poll::Ready(()) } else { Poll::Pending }).await;
        }
    }

    /// One poll of `step` in a turn, with `asked` as its waker.
    async fn turn<F: Future>(&self, mut step: Pin<&mut F>, asked: &Arc<Asked>) -> Poll<F::Output> {
        let waker = Waker::from(asked.clone());
        // Since when this poll has been asked for: by what the step waited on, or by the turn
        // it was handed in line.
        let mut ready = asked.at.swap(0, Relaxed);
        let turn = match self.free.try_acquire() {
            Ok(turn) => turn,
            Err(_) => {
                let _waiting = Counted::new(&self.waiting);
                let mut turn = std::pin::pin!(self.free.acquire());
                let turn = std::future::poll_fn(|_| turn.as_mut().poll(&mut Context::from_waker(&waker))).await;
                ready = asked.at.swap(0, Relaxed);
                turn.expect("the turns are never closed")
            }
        };
        // A lent turn is taken for good, here and not after the poll, so a step that panics in
        // its poll leaves the listener no turn it did not have.
        let own = !self.keeps();
        let _turn = if own {
            Some(turn)
        } else {
            turn.forget();
            None
        };
        let mut began = Instant::now();
        let now = self.at(began);
        let last = self.ended.load(Relaxed);
        if now.saturating_sub(last) > self.owes_at_most {
            self.owed.store(0, Relaxed);
        }
        if own && self.owed.load(Relaxed) < self.cost.load(Relaxed) && now.saturating_sub(last) < self.took.load(Relaxed) {
            // The last step poll took longer than the others have had since, and the steps are
            // not owed a poll: the others go first.
            if ready == 0 {
                ready = now.max(1);
            }
            tokio::task::yield_now().await;
            began = Instant::now();
        }
        // What the thread ran while this poll was asked for and waited, but for what came before
        // the thread's last step poll: the step polled then counted that.
        if ready != 0 {
            let here = ENDED.get().map_or(0, |ended| self.at(ended));
            self.owe(self.at(began).saturating_sub(ready.max(here)));
        } else {
            self.owe(0);
        }
        let polled = std::future::poll_fn(|_| Poll::Ready(step.as_mut().poll(&mut Context::from_waker(&waker)))).await;
        let ended = Instant::now();
        let took = u64::try_from(ended.saturating_duration_since(began).as_nanos()).unwrap_or(u64::MAX);
        let cost = self.cost.load(Relaxed);
        ENDED.set(Some(ended));
        self.ended.store(self.at(ended), Relaxed);
        self.took.store(took, Relaxed);
        self.cost.store(if cost == 0 { took } else { cost - cost / 8 + took / 8 }, Relaxed);
        self.owed(|owed| owed.saturating_sub(took));
        self.take_back();
        polled
    }
}

/// The waker of a step polled in turns: it notes when the step's next poll was first asked for,
/// then asks the connection's task for it. How long that poll then waits for its thread is the
/// time the steps are owed, and a thread with nothing else to run never keeps it waiting.
struct Asked {
    task: Waker,
    /// What `at` counts nanoseconds from: the turns' own start.
    since: Instant,
    /// When the next poll was first asked for, or 0 when it has not been since the last.
    ///
    /// Known, and left as measured: a poll of the step alone (rule 1) neither reads nor clears
    /// this, so a wake noted before it stays until the step's next poll in a turn. That poll
    /// then counts its thread's time since the wake (or since the thread's last step poll, if
    /// that was later) as owed: once each time a step goes from turns to alone and back, and
    /// [`OWED_AT_MOST`] at most.
    at: AtomicU64,
}

impl std::task::Wake for Asked {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let at = u64::try_from(self.since.elapsed().as_nanos()).unwrap_or(u64::MAX).max(1);
        let _ = self.at.compare_exchange(0, at, Relaxed, Relaxed);
        self.task.wake_by_ref();
    }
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
    use std::time::Duration;

    type Order = Arc<std::sync::Mutex<Vec<usize>>>;

    /// What [`busy`] notes in an `Order`, where a step notes its name.
    const BUSY: usize = usize::MAX;

    /// Keeps the thread busy for `busy`.
    fn hold(busy: Duration) {
        let began = Instant::now();
        while began.elapsed() < busy {
            std::hint::spin_loop();
        }
    }

    /// Keeps the thread busy for `busy`, then gives way to the runtime once, still ready.
    async fn spin(busy: Duration) {
        hold(busy);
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

    /// Whether a listener whose step is `step` takes turns.
    fn takes_turns<Raw: 'static, F: 'static>(_step: impl Fn(Raw) -> F) -> bool {
        taken::<Raw, F>()
    }

    /// The plain step's type is read from `app::plain` itself: were its signature to change,
    /// `taken` would no longer know it and plain connections would start to take turns.
    #[test]
    fn a_plain_listener_takes_no_turns() {
        assert!(!takes_turns(crate::app::plain::<tokio::net::TcpStream>));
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
    ///
    /// What is asserted is a count of polls, and it holds whatever the clock reads: there is one
    /// turn, so one step at most is runnable, and the step handed the turn after it is queued
    /// behind the task. A step whose thread the system kept off its CPU, so that it does not
    /// yield (rule 3), changes neither.
    #[tokio::test]
    async fn a_ready_task_runs_between_contending_steps() {
        // With nothing owed, which a test thread the system leaves off its CPU would earn.
        let turns = Arc::new(Turns { owes_at_most: 0, ..Turns::with(1) });
        let order = Order::default();
        let mut steps = tokio::task::JoinSet::new();
        for name in 0..24 {
            let (turns, order) = (turns.clone(), order.clone());
            steps.spawn(async move { turns.stepped(std::pin::pin!(step(name, 8, Duration::from_millis(1), order))).await });
        }
        // Let the steps start, then have a task woken as a request on an established connection
        // wakes one, several times over. The steps have more polls to go than the runtime runs
        // tasks before it comes back to this one, so without turns each such task would find
        // every step ahead of it.
        let mut worst = 0;
        for _ in 0..8 {
            tokio::task::yield_now().await;
            let before = order.lock().unwrap().len();
            let order = order.clone();
            let seen = tokio::spawn(async move { order.lock().unwrap().len() }).await.unwrap();
            worst = worst.max(seen - before);
        }
        while steps.join_next().await.is_some() {}
        assert_eq!(order.lock().unwrap().len(), 192);
        assert!(worst <= 2, "a ready task ran after {worst} more step polls");
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }

    /// On a worker that always has another task ready, a yield lasts as long as the runtime runs
    /// that task before it polls the I/O driver again. The steps are owed the time a step waited
    /// through it, so they are polled in runs, not one poll a yield.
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
        // of two shows no lent turn. The steps are owed 10 ms at most and a poll takes 1 ms, so
        // they are polled in runs of nine (measured), nine times over; the longest of those is
        // under four only if the system keeps the thread off its CPU during every one of them.
        assert!(run >= 4, "the longest run of step polls was {run}, of {polls} among {others}");
        assert_eq!(polls, 80);
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }

    /// The steps are owed the time the others had, up to a bound. Turns are lent for the polls
    /// of the mean length that are owed beyond the one about to begin, to the steps in line and
    /// no more of them, and each lent turn is kept by whoever takes it, so the listener returns
    /// to its own.
    #[tokio::test]
    async fn steps_are_lent_turns_for_the_time_they_are_owed() {
        let turns = Arc::new(Turns::with(1));
        turns.waiting.store(8, Relaxed);
        turns.owe(5_000_000);
        assert_eq!((at_rest(&turns), turns.owed.load(Relaxed)), ((1, 0, 8, 0), 5_000_000), "no step poll has been timed yet");
        turns.cost.store(1_000_000, Relaxed);
        turns.waiting.store(0, Relaxed);
        turns.owe(0);
        assert_eq!(at_rest(&turns), (1, 0, 0, 0), "no step is in line");
        turns.waiting.store(8, Relaxed);
        turns.owed.store(1_900_000, Relaxed);
        turns.owe(0);
        assert_eq!(at_rest(&turns), (1, 0, 8, 0), "the steps are owed less than two polls");
        turns.owe(3_100_000);
        assert_eq!(at_rest(&turns), (5, 4, 8, 0));
        turns.owe(0);
        assert_eq!(at_rest(&turns), (5, 4, 8, 0), "the turns for what is owed are lent already");
        // Not alone in its step, so each takes a turn. A step that panics in a lent turn has
        // taken it all the same.
        turns.waiting.store(0, Relaxed);
        turns.stepping.fetch_add(1, Relaxed);
        let panics = turns.clone();
        let step = async move { panics.stepped(std::pin::pin!(async { panic!("the step's own") })).await };
        assert!(tokio::spawn(step).await.unwrap_err().is_panic());
        assert_eq!(at_rest(&turns), (4, 3, 0, 1));
        // The next takes a lent turn too, and after its poll the turns lent that no step is in
        // line to take are taken back.
        turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        assert_eq!(at_rest(&turns), (1, 0, 0, 1));
        // One of the listener's own is given back.
        turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        assert_eq!(at_rest(&turns), (1, 0, 0, 1));
        turns.cost.store(1_000_000, Relaxed);
        turns.waiting.store(3, Relaxed);
        turns.owe(u64::MAX);
        assert_eq!((turns.lent.load(Relaxed), turns.owed.load(Relaxed)), (3, OWED_AT_MOST));
        turns.waiting.store(1_000, Relaxed);
        turns.owe(0);
        assert_eq!(turns.lent.load(Relaxed), (OWED_AT_MOST / 1_000_000) as usize - 1);
        turns.cost.store(1, Relaxed);
        turns.owe(0);
        assert_eq!(turns.lent.load(Relaxed), LENDS_AT_MOST - 1);
    }

    /// Each poll in a turn takes its length off what the steps are owed, and what is left
    /// lapses when no poll in a turn has ended for as long as the most that is owed.
    #[tokio::test]
    async fn what_is_owed_is_used_by_polls_and_lapses() {
        // Seconds are owed, so a thread the system keeps off its CPU for less than 8 s during
        // the poll leaves some of it owed.
        let mut turns = Turns { owes_at_most: 10_000_000_000, ..Turns::with(1) };
        turns.stepping.fetch_add(1, Relaxed);
        turns.owe(8_000_000_000);
        turns.stepped(std::pin::pin!(async { hold(Duration::from_millis(5)) })).await;
        let owed = turns.owed.load(Relaxed);
        assert!((1..=7_995_000_000).contains(&owed), "{owed} ns are owed after a poll of 5 ms took its length off 8 s");
        // What is owed now lapses after 20 ms, and the thread is held for more than that.
        turns.owes_at_most = 20_000_000;
        hold(Duration::from_millis(30));
        turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        assert_eq!(turns.owed.load(Relaxed), 0);
    }

    /// A step that polls once, keeping the thread for 50 ms, and notes in `owed` what the steps
    /// were owed when its poll began. The two tests below hold a thread for tens of milliseconds
    /// at a time and tell their outcomes apart by 25 ms or more, so a thread the system keeps
    /// off its CPU for less than that changes neither.
    async fn owed_at_its_poll(turns: Arc<Turns>, owed: Arc<std::sync::Mutex<Vec<u64>>>) {
        let step = async {
            owed.lock().unwrap().push(turns.owed.load(Relaxed));
            hold(Duration::from_millis(50));
        };
        turns.stepped(std::pin::pin!(step)).await;
    }

    /// Two steps that yielded through the same time are owed it once, and the second is owed
    /// nothing for the first's poll: it was not the others' time.
    #[tokio::test]
    async fn a_yield_is_owed_once_and_not_for_another_steps_poll() {
        let turns = Arc::new(Turns { owes_at_most: 2_000_000_000, ..Turns::with(2) });
        turns.stepping.fetch_add(1, Relaxed);
        let owed = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut tasks = tokio::task::JoinSet::new();
        // The first is polled at once. The second and the third follow it sooner than its poll
        // took, so each yields holding a turn, and the third waits through the second's poll.
        for _ in 0..3 {
            tasks.spawn(owed_at_its_poll(turns.clone(), owed.clone()));
        }
        // Ready while the two yield, so the runtime polls it before it comes back to them.
        tasks.spawn(async { hold(Duration::from_millis(100)) });
        while tasks.join_next().await.is_some() {}
        let owed = owed.lock().unwrap();
        assert_eq!(owed[0], 0);
        assert!(owed[1] >= 90_000_000, "{owed:?}: the second waited through 100 ms of another task");
        // Those 100 ms less the second's poll of 50 ms, with nothing more for the third's wait.
        assert!(owed[2] < 75_000_000, "{owed:?}: 50 ms, or 100 ms and more with the 100 ms or the second's poll owed again");
        assert_eq!(at_rest(&turns), (2, 0, 0, 1));
    }

    /// Time a step that waited in the runtime's queue was owed for is not owed again to the
    /// step that yielded through it.
    #[tokio::test]
    async fn a_wait_in_the_queue_and_a_yield_through_it_are_owed_once() {
        let turns = Arc::new(Turns { owes_at_most: 2_000_000_000, ..Turns::with(1) });
        turns.stepping.fetch_add(1, Relaxed);
        let owed = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut tasks = tokio::task::JoinSet::new();
        // The first is polled at once, the second yields holding the listener's turn, and the
        // third waits in line.
        for _ in 0..3 {
            tasks.spawn(owed_at_its_poll(turns.clone(), owed.clone()));
        }
        // The third is lent a turn, and waits in the runtime's queue behind 75 ms of this task.
        let lender = turns.clone();
        tasks.spawn(async move {
            lender.lent.fetch_add(1, Relaxed);
            lender.free.add_permits(1);
            hold(Duration::from_millis(75));
        });
        while tasks.join_next().await.is_some() {}
        let owed = owed.lock().unwrap();
        assert_eq!(owed[0], 0);
        assert!(owed[1] >= 65_000_000, "{owed:?}: the third waited behind 75 ms of another task");
        // Those 75 ms less the third's poll of 50 ms, and nothing more for the second's yield.
        assert!(owed[2] < 60_000_000, "{owed:?}: 25 ms, or 100 ms with the 75 ms owed again");
        assert_eq!(at_rest(&turns), (1, 0, 0, 1));
    }

    /// A step whose thread had nothing to run while the step waited is owed nothing for it. The
    /// timer's 200 ms would all be owed otherwise, and half of it is allowed for a thread the
    /// system is slow to run once the timer has fired.
    #[tokio::test]
    async fn a_step_is_owed_nothing_for_the_time_its_thread_was_idle() {
        let turns = Turns { owes_at_most: 2_000_000_000, ..Turns::with(1) };
        turns.stepping.fetch_add(1, Relaxed);
        turns.stepped(std::pin::pin!(std::future::ready(()))).await;
        turns.stepped(std::pin::pin!(tokio::time::sleep(Duration::from_millis(200)))).await;
        let owed = turns.owed.load(Relaxed);
        assert!(owed < 100_000_000, "{owed} ns are owed after a step waited 200 ms for a timer");
    }

    /// A step dropped while it waits in line, or in the yield it holds its turn through, gives
    /// its place and its turn back.
    #[tokio::test]
    async fn a_dropped_step_leaves_the_turns_whole() {
        let turns = Arc::new(Turns { owes_at_most: 0, ..Turns::with(1) });
        let mut steps = tokio::task::JoinSet::new();
        for name in 0..6 {
            let turns = turns.clone();
            steps.spawn(async move {
                turns.stepped(std::pin::pin!(step(name, 2, Duration::from_millis(10), Order::default()))).await
            });
        }
        // One pass: the first is polled alone, the second in a turn, the third yields holding
        // its turn and the others wait in line behind it. A step yields when it follows the
        // last poll sooner than that poll's 10 ms, and for no step to be left holding the turn
        // the system would have to keep the thread off its CPU that long four times running.
        tokio::task::yield_now().await;
        assert!(turns.waiting.load(Relaxed) > 0 && turns.free.available_permits() == 0, "{:?}", at_rest(&turns));
        steps.shutdown().await;
        assert_eq!(at_rest(&turns), (1, 0, 0, 0));
    }
}
