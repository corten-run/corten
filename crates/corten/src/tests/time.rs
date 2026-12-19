//! `corten::time`: on a per-core worker waits are the worker's own and end after their deadline;
//! anywhere else they are Tokio's, paused clock included. Margins are seconds: how late a wait
//! ends under load is measured, not tested here.
use crate::time::{interval, interval_at, sleep, sleep_until, timeout, Instant, MissedTickBehavior, Sleep};
use std::pin::pin;
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::{
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};

const _: () = {
    const fn send<T: Send>() {}
    send::<Sleep>();
};

/// Long enough that a wait which ended this much late was not ended by its own deadline.
const LATE: Duration = Duration::from_secs(5);

/// A wait moved to another thread after its first poll: long enough that a stalled thread does
/// not find it due at that poll.
#[cfg(target_os = "linux")]
const MOVED: Duration = Duration::from_millis(200);

#[tokio::test(start_paused = true)]
async fn off_a_worker_waits_are_tokios_and_follow_its_paused_clock() {
    let start = Instant::now();
    sleep(Duration::from_secs(3600)).await;
    assert_eq!(start.elapsed(), Duration::from_secs(3600), "the paused clock moved to the deadline and no further");
    let never = std::future::pending::<()>();
    assert!(timeout(Duration::from_secs(60), never).await.is_err());
    assert_eq!(timeout(Duration::from_secs(60), async { 7 }).await, Ok(7));
    // A deadline already past is ready at once, and one too far for an `Instant` waits.
    sleep_until(start).await;
    assert!(sleep(Duration::MAX).deadline() > Instant::now() + Duration::from_secs(86_400 * 365));
    #[cfg(target_os = "linux")]
    assert_eq!(crate::time::queued_here(), (0, 0), "nothing is queued off a worker");
}

#[test]
fn off_a_worker_a_wait_moved_later_or_earlier_ends_at_its_new_deadline() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        let start = Instant::now();
        let mut wait = pin!(sleep(Duration::from_secs(3600)));
        wait.as_mut().reset(start + Duration::from_millis(20));
        wait.as_mut().await;
        assert!(start.elapsed() >= Duration::from_millis(20) && start.elapsed() < LATE);
        assert!(wait.is_elapsed());
    });
}

/// When each of six ticks was due and came, from the start, for an interval that misses three
/// ticks after its second: `tick` waits for the next.
macro_rules! ticks {
    ($interval:ident, $start:ident) => {{
        let mut ticks = Vec::new();
        for n in 0..6 {
            if n == 2 {
                tokio::time::sleep(Duration::from_secs(35)).await;
            }
            let due = $interval.tick().await;
            ticks.push(((due - $start).as_secs(), ($start.elapsed()).as_secs()));
        }
        ticks
    }};
}

#[tokio::test(start_paused = true)]
async fn off_a_worker_an_interval_ticks_as_tokios_does_however_it_follows_a_late_tick() {
    for behavior in [MissedTickBehavior::Burst, MissedTickBehavior::Delay, MissedTickBehavior::Skip] {
        let period = Duration::from_secs(10);
        let start = Instant::now();
        let mut ours = interval_at(start, period);
        ours.set_missed_tick_behavior(behavior);
        assert_eq!((ours.period(), ours.missed_tick_behavior()), (period, behavior));
        let ours = ticks!(ours, start);
        let start = Instant::now();
        let mut theirs = tokio::time::interval_at(start, period);
        theirs.set_missed_tick_behavior(behavior);
        assert_eq!(ours, ticks!(theirs, start), "{behavior:?}");
    }
    // Started again, the next tick is a period on.
    let mut every = crate::time::interval(Duration::from_secs(10));
    every.tick().await;
    sleep(Duration::from_secs(3)).await;
    every.reset();
    let start = Instant::now();
    every.tick().await;
    assert_eq!(start.elapsed(), Duration::from_secs(10));
}

/// When each tick was due and came, from the start, for an interval of 10 s started again now
/// and then 4 s on: `reset_immediately` and `reset_after`.
macro_rules! restarted {
    ($interval:ident, $start:ident) => {{
        let mut ticks = Vec::new();
        let due = $interval.tick().await;
        ticks.push(((due - $start).as_secs(), $start.elapsed().as_secs()));
        tokio::time::sleep(Duration::from_secs(3)).await;
        $interval.reset_immediately();
        for _ in 0..2 {
            let due = $interval.tick().await;
            ticks.push(((due - $start).as_secs(), $start.elapsed().as_secs()));
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        $interval.reset_after(Duration::from_secs(4));
        for _ in 0..2 {
            let due = $interval.tick().await;
            ticks.push(((due - $start).as_secs(), $start.elapsed().as_secs()));
        }
        ticks
    }};
}

#[tokio::test(start_paused = true)]
async fn off_a_worker_an_interval_started_again_ticks_as_tokios_does() {
    let period = Duration::from_secs(10);
    let start = Instant::now();
    let mut ours = interval_at(start, period);
    let ours = restarted!(ours, start);
    let start = Instant::now();
    let mut theirs = tokio::time::interval_at(start, period);
    let theirs = restarted!(theirs, start);
    assert_eq!(ours, theirs);
    // Ticks at 0, then at once at 3 and a period on at 13, then 4 s after 14 and a period on.
    assert_eq!(ours, [(0, 0), (3, 3), (13, 13), (18, 18), (28, 28)]);
}

/// After a tick, a task that does not ask for the next is not woken for it, as with Tokio's
/// interval, whose next wait is given to the timer only when `tick` polls it.
#[tokio::test(start_paused = true)]
async fn off_a_worker_an_interval_not_ticked_again_wakes_no_task_as_tokios_does() {
    struct Wakes(std::sync::atomic::AtomicUsize);
    impl std::task::Wake for Wakes {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let wakes = || std::sync::Arc::new(Wakes(std::sync::atomic::AtomicUsize::new(0)));
    let (ours_woken, theirs_woken) = (wakes(), wakes());
    let period = Duration::from_secs(10);
    let mut ours = interval(period);
    let mut theirs = tokio::time::interval(period);
    let ours_waker = std::task::Waker::from(ours_woken.clone());
    let theirs_waker = std::task::Waker::from(theirs_woken.clone());
    assert!(ours.poll_tick(&mut std::task::Context::from_waker(&ours_waker)).is_ready());
    assert!(theirs.poll_tick(&mut std::task::Context::from_waker(&theirs_waker)).is_ready());
    // Past the next tick of each, on the paused clock.
    sleep(period * 2 + Duration::from_secs(5)).await;
    let woken = |w: &std::sync::Arc<Wakes>| w.0.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!((woken(&ours_woken), woken(&theirs_woken)), (0, 0), "neither interval woke its last task");
    // Each still ticks when asked: the tick missed, at once.
    assert_eq!(ours.tick().await - theirs.tick().await, Duration::ZERO);
}

/// On a worker, a wait not polled since it was made or moved reads as not ended, even past its
/// deadline, as Tokio's does; polled to its end, it reads as ended.
#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_wait_not_polled_has_not_ended_past_its_deadline_as_tokios() {
    let (made, moved, ended, theirs) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut ours = Box::pin(sleep(Duration::from_millis(1)));
            let theirs = tokio::time::sleep(Duration::from_millis(1));
            std::thread::sleep(Duration::from_millis(3));
            let made = ours.is_elapsed();
            ours.as_mut().await;
            ours.as_mut().reset(Instant::now() + Duration::from_millis(1));
            std::thread::sleep(Duration::from_millis(3));
            let moved = ours.is_elapsed();
            ours.as_mut().await;
            (made, moved, ours.is_elapsed(), theirs.is_elapsed())
        }))
    });
    assert_eq!((made, moved, theirs), (false, false, false), "not polled, not ended");
    assert!(ended, "polled to its end, ended");
}

#[tokio::test(start_paused = true)]
async fn off_a_worker_a_timeout_hands_out_its_future_and_takes_one_to_make_as_tokios_does() {
    use std::future::IntoFuture;
    // Not a future, but makes one: `timeout` takes it as Tokio's does.
    struct Seven;
    impl IntoFuture for Seven {
        type Output = u32;
        type IntoFuture = std::future::Ready<u32>;
        fn into_future(self) -> Self::IntoFuture {
            std::future::ready(7)
        }
    }
    struct Never;
    impl IntoFuture for Never {
        type Output = u32;
        type IntoFuture = std::future::Pending<u32>;
        fn into_future(self) -> Self::IntoFuture {
            std::future::pending()
        }
    }
    let minute = Duration::from_secs(60);
    assert_eq!(timeout(minute, Seven).await, Ok(7));
    assert_eq!(tokio::time::timeout(minute, Seven).await.ok(), Some(7));
    let start = Instant::now();
    assert!(crate::time::timeout_at(start + minute, Never).await.is_err());
    assert!(tokio::time::timeout_at(start + 2 * minute, Never).await.is_err());
    assert_eq!(start.elapsed(), 2 * minute, "each ended at its deadline");

    // The future it runs, moved sooner through `get_mut`: it ends then, within the timeout.
    let start = Instant::now();
    let mut ours = timeout(minute, Box::pin(tokio::time::sleep(Duration::from_secs(3600))));
    let mut theirs = tokio::time::timeout(minute, Box::pin(tokio::time::sleep(Duration::from_secs(3600))));
    ours.get_mut().as_mut().reset(start + Duration::from_secs(5));
    theirs.get_mut().as_mut().reset(start + Duration::from_secs(5));
    assert_eq!(ours.get_ref().deadline(), theirs.get_ref().deadline());
    let (ours, theirs) = tokio::join!(ours, theirs);
    assert_eq!((ours.is_ok(), theirs.is_ok()), (true, true));
    assert_eq!(start.elapsed(), Duration::from_secs(5));
}
/// A wake counter for polling a wait by hand.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Count(AtomicUsize);

#[cfg(target_os = "linux")]
impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, SeqCst);
    }
}

#[cfg(target_os = "linux")]
fn counted() -> (Arc<Count>, Waker) {
    let count = Arc::new(Count::default());
    (count.clone(), Waker::from(count))
}

/// Polls `future` once with `waker`.
#[cfg(target_os = "linux")]
fn poll_with<F: Future + ?Sized>(future: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

/// Runs `body` on a thread of its own, which `worker_runtime` marks as a per-core worker's.
#[cfg(target_os = "linux")]
fn on_a_worker<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(body).join().expect("the worker's body returned")
}

/// The workers' runtime, with the calling thread marked as its worker's.
#[cfg(target_os = "linux")]
fn worker_runtime() -> tokio::runtime::Runtime {
    let runtime = crate::app::WorkerPool::runtime().unwrap();
    crate::time::on_worker_thread(runtime.handle());
    runtime
}

/// `body`, failed if it has not ended within `LATE`: a wait nothing wakes fails the test rather
/// than hanging it. The timeout is Tokio's, so it can wake the worker only that late.
#[cfg(target_os = "linux")]
async fn within_late<T>(body: impl Future<Output = T>) -> T {
    tokio::time::timeout(LATE, body).await.expect("the test's body ended within LATE")
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_waits_are_queued_there_and_end_after_their_deadlines() {
    let (late, queued) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut late = Vec::new();
            for n in 0..20u64 {
                let wait = Duration::from_micros(1_300 + n * 97);
                let start = Instant::now();
                sleep(wait).await;
                late.push(start.elapsed().checked_sub(wait).expect("never before the deadline"));
            }
            (late, crate::time::queued_here())
        }))
    });
    // One wait the thread was kept from polling until its deadline had passed is never queued.
    assert!(matches!(queued, (19..=20, 0)), "each was queued on the worker, and left it: {queued:?}");
    assert!(late.iter().all(|late| *late < LATE), "{late:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn many_waits_on_a_worker_end_after_their_deadlines_and_dropped_ones_leave_the_queue() {
    let (ended, queued) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut tasks = Vec::new();
            for n in 0..300u64 {
                tasks.push(tokio::spawn(async move {
                    let wait = Duration::from_micros(500 + (n * 7919) % 4_000);
                    let start = Instant::now();
                    if n % 3 == 0 {
                        // Dropped long before its deadline.
                        let cut = timeout(Duration::from_millis(1), sleep(wait + LATE)).await;
                        return cut.is_err() && start.elapsed() < LATE;
                    }
                    sleep(wait).await;
                    start.elapsed() >= wait
                }));
            }
            let mut ended = 0;
            for task in tasks {
                ended += usize::from(task.await.unwrap());
            }
            (ended, crate::time::queued_here())
        }))
    });
    assert_eq!(ended, 300, "every wait ended after its deadline, every cut one was cut");
    // Each cut task queued its wait and its timeout; each other task its wait.
    assert!(matches!(queued, (399..=400, 0)), "all were queued, and none is left: {queued:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_sooner_wait_moves_the_workers_timer_earlier() {
    let waited = on_a_worker(|| {
        worker_runtime().block_on(async {
            // Sets the timer for an hour, then for five milliseconds.
            let _far = tokio::spawn(sleep(Duration::from_secs(3600)));
            tokio::task::yield_now().await;
            let start = Instant::now();
            tokio::time::timeout(LATE, sleep(Duration::from_millis(5))).await.expect("the sooner wait ended");
            start.elapsed()
        })
    });
    assert!(waited >= Duration::from_millis(5) && waited < LATE, "{waited:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_queued_wait_moved_later_or_earlier_ends_at_its_new_deadline() {
    let (later, earlier) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let start = Instant::now();
            // Far enough off that the thread is not kept from its first poll until then.
            let mut wait = pin!(sleep(Duration::from_millis(50)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            wait.as_mut().reset(start + Duration::from_millis(100));
            wait.as_mut().await;
            let later = start.elapsed();
            let start = Instant::now();
            let mut wait = pin!(sleep(Duration::from_secs(3600)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            wait.as_mut().reset(start + Duration::from_millis(5));
            wait.as_mut().await;
            (later, start.elapsed())
        }))
    });
    assert!(later >= Duration::from_millis(100) && later < LATE, "{later:?}");
    assert!(earlier >= Duration::from_millis(5) && earlier < LATE, "{earlier:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn the_waker_of_the_last_poll_is_the_one_woken() {
    let (first, second) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            // Far enough off that the thread is not kept from its polls until then.
            let mut wait = pin!(sleep(Duration::from_millis(100)));
            let (first, one) = counted();
            let (second, two) = counted();
            assert!(poll_with(wait.as_mut(), &one).is_pending());
            assert!(poll_with(wait.as_mut(), &two).is_pending());
            sleep(Duration::from_millis(300)).await;
            (first.0.load(SeqCst), second.0.load(SeqCst))
        }))
    });
    assert_eq!((first, second), (0, 1));
}

#[cfg(target_os = "linux")]
#[test]
fn a_worker_runtime_that_ends_wakes_its_waits_and_they_finish_on_tokios_timer() {
    let (woken, queued, ended) = on_a_worker(|| {
        let runtime = worker_runtime();
        let (count, waker) = counted();
        let mut wait = Box::pin(sleep(Duration::from_millis(200)));
        runtime.block_on(async {
            assert!(poll_with(wait.as_mut(), &waker).is_pending());
            // Waits a task still holds when its runtime ends.
            tokio::spawn(sleep(Duration::from_secs(3600)));
            tokio::task::yield_now().await;
        });
        drop(runtime);
        let woken = count.0.load(SeqCst);
        let queued = crate::time::queued_here().1;
        // The next runtime on the thread starts a queue of its own; the wait goes to Tokio's.
        let start = Instant::now();
        worker_runtime().block_on(async {
            tokio::time::timeout(LATE, async {
                wait.as_mut().await;
                sleep(Duration::from_millis(1)).await;
            })
            .await
            .expect("the woken wait ended on Tokio's timer");
        });
        (woken, queued, start.elapsed() < LATE)
    });
    assert_eq!((woken, queued, ended), (1, 0, true));
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_an_interval_ticks_after_each_due_time_on_the_workers_queue() {
    let (late, queued) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let start = Instant::now();
            let period = Duration::from_millis(20);
            let mut every = interval_at(start, period);
            let mut late = Vec::new();
            for n in 0..6u32 {
                let due = every.tick().await;
                assert_eq!(due, start + period * n);
                late.push(Instant::now().checked_duration_since(due).expect("never before it is due"));
            }
            (late, crate::time::queued_here())
        }))
    });
    assert!(late.iter().all(|late| *late < LATE), "{late:?}");
    // The first tick was due at once and each later one was queued; the next is queued when the
    // interval is next polled.
    assert!(matches!(queued, (4..=5, 0)), "{queued:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_busy_worker_ends_a_wait_whose_timer_went_off_before_another_was_queued() {
    let ended = on_a_worker(|| {
        worker_runtime().block_on(async {
            // A task that always has more to do: the worker never waits for I/O, so its park
            // hooks never run and only the backstop ends waits.
            let busy = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let spinning = busy.clone();
            tokio::spawn(async move {
                while spinning.load(SeqCst) {
                    tokio::task::yield_now().await;
                }
            });
            let due = tokio::spawn(sleep(Duration::from_millis(5)));
            tokio::task::yield_now().await;
            // The timer goes off while the worker cannot look; then a later wait is queued.
            std::thread::sleep(Duration::from_millis(20));
            let mut later = pin!(sleep(Duration::from_secs(3600)));
            assert!(poll_with(later.as_mut(), &Waker::noop().clone()).is_pending());
            let ended = tokio::time::timeout(LATE, due).await.is_ok();
            busy.store(false, SeqCst);
            ended
        })
    });
    assert!(ended, "the due wait ended though the worker was busy");
}

#[cfg(target_os = "linux")]
#[test]
fn waits_due_within_one_step_set_the_workers_timer_once() {
    let tries = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut tries = Vec::new();
            // A thread stalled past the deadline while the waits were queued has its timer go off
            // and be set again in between, which is not what is counted here: that try is taken
            // again, up to five times.
            for _ in 0..5 {
                let began = Instant::now();
                let deadline = began + Duration::from_millis(20);
                let before = crate::time::timer_sets_here();
                // Ten waits a microsecond apart, made latest first: each is sooner than the last,
                // yet all fall in the same step, or the next one.
                let waits: Vec<_> =
                    (0..10u64).rev().map(|n| tokio::spawn(sleep_until(deadline + Duration::from_micros(n)))).collect();
                tokio::task::yield_now().await;
                let sets = crate::time::timer_sets_here() - before;
                let stalled = began.elapsed() >= Duration::from_millis(10);
                for wait in waits {
                    wait.await.unwrap();
                }
                tries.push((sets, Instant::now() - deadline));
                if (1..=2).contains(&sets) || !stalled {
                    break;
                }
                // Parked once, the worker clears the timer the stalled try left set.
                sleep(Duration::from_millis(1)).await;
            }
            tries
        }))
    });
    let &(sets, late) = tries.last().unwrap();
    assert!((1..=2).contains(&sets), "the timer was set {sets} times (tries {tries:?})");
    assert!(late < LATE, "{late:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_wait_moved_to_another_thread_ends_there_on_tokios_timer_and_its_worker_lets_it_go() {
    let (waited, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let start = Instant::now();
            let mut moved = Box::pin(sleep(MOVED));
            let mut dropped = Box::pin(sleep(Duration::from_secs(3600)));
            assert!(poll_with(moved.as_mut(), &Waker::noop().clone()).is_pending());
            assert!(poll_with(dropped.as_mut(), &Waker::noop().clone()).is_pending());
            assert_eq!(crate::time::queued_here().1, 2);
            let waited = std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
                runtime.block_on(async { tokio::time::timeout(LATE, moved.as_mut()).await }).expect("the moved wait ended");
                drop(dropped);
                start.elapsed()
            })
            .join()
            .unwrap();
            // The worker lets go of both at its next park.
            tokio::time::sleep(Duration::from_millis(5)).await;
            (waited, crate::time::queued_here().1)
        })
    });
    assert!(waited >= MOVED && waited < LATE, "{waited:?}");
    assert_eq!(queued, 0, "the worker let go of the waits polled and dropped elsewhere");
}

/// A wait first polled on one per-core worker and then awaited on another is Tokio's on the
/// second, and ends at its deadline. Only the first worker takes the lock to let go of it: the
/// second, with a queue of its own, parks as before.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_moved_between_two_workers_ends_at_its_deadline_and_only_its_first_worker_lets_it_go() {
    let (to_second, from_first) = std::sync::mpsc::channel();
    let (to_first, from_second) = std::sync::mpsc::channel();
    let first = std::thread::spawn(move || {
        let runtime = worker_runtime();
        let before = crate::time::let_goes_here();
        runtime.block_on(async {
            let start = Instant::now();
            let mut moved = Box::pin(sleep(MOVED));
            assert!(poll_with(moved.as_mut(), &Waker::noop().clone()).is_pending());
            assert_eq!(crate::time::queued_here().1, 1);
            to_second.send((start, moved)).unwrap();
        });
        from_second.recv_timeout(LATE).expect("the second worker awaited the wait");
        runtime.block_on(within_late(async {
            // The first worker lets go of it when its backstop task runs or at its next park.
            sleep(Duration::from_millis(5)).await;
            (crate::time::queued_here().1, crate::time::let_goes_here() - before)
        }))
    });
    let second = std::thread::spawn(move || {
        worker_runtime().block_on(within_late(async {
            // A queue of its own first.
            sleep(Duration::from_millis(1)).await;
            let before = crate::time::let_goes_here();
            let (start, moved) = tokio::task::spawn_blocking(move || from_first.recv_timeout(LATE)).await.unwrap().unwrap();
            moved.await;
            let waited = start.elapsed();
            to_first.send(()).unwrap();
            sleep(Duration::from_millis(5)).await;
            (waited, crate::time::queued_here().1, crate::time::let_goes_here() - before)
        }))
    });
    let (waited, second_queued, second_let_goes) = second.join().expect("the second worker's body returned");
    let (first_queued, first_let_goes) = first.join().expect("the first worker's body returned");
    assert!(waited >= MOVED && waited < LATE, "{waited:?}");
    assert_eq!(second_queued, 0, "the moved wait was not queued on the second worker");
    assert_eq!(second_let_goes, 0, "the second worker did not take the lock");
    assert_eq!(first_queued, 0, "the first worker let go of the moved wait");
    assert!(first_let_goes >= 1, "the first worker took the lock to let go of it");
}

/// The longest wait there is, on a worker: it is queued for about thirty years on, as Tokio's
/// would be, and the worker's timer still serves a sooner wait.
#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_wait_of_duration_max_is_queued_far_off_and_sooner_waits_still_end() {
    let (far, queued, waited, gone) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let start = Instant::now();
            let mut longest = Box::pin(sleep(Duration::MAX));
            assert!(poll_with(longest.as_mut(), &Waker::noop().clone()).is_pending());
            let queued = crate::time::queued_here().1;
            assert_eq!(timeout(Duration::MAX, async { 7 }).await, Ok(7));
            sleep(Duration::from_millis(5)).await;
            let waited = start.elapsed();
            let far = longest.deadline() - start;
            drop(longest);
            sleep(Duration::from_millis(1)).await;
            (far, queued, waited, crate::time::queued_here().1)
        }))
    });
    assert!(far > Duration::from_secs(86_400 * 365 * 29), "{far:?}");
    assert_eq!(queued, 1, "the longest wait was queued on the worker");
    assert!(waited >= Duration::from_millis(5) && waited < LATE, "{waited:?}");
    assert_eq!(gone, 0, "the dropped wait left the queue");
}

/// The step a deadline rounds up to, at the edges: one more than a whole number of nanoseconds a
/// `u64` holds is taken as that, less a step, and rounding up does not overflow.
#[cfg(target_os = "linux")]
#[test]
fn a_deadline_rounds_up_to_the_next_step_without_overflow() {
    let start = std::time::Instant::now();
    let step = Duration::from_micros(50);
    let after = |at| crate::time::step_after(start, at) - start;
    assert_eq!(after(start), Duration::ZERO);
    assert_eq!(after(start.checked_sub(Duration::from_secs(1)).unwrap_or(start)), Duration::ZERO);
    assert_eq!(after(start + Duration::from_nanos(1)), step);
    assert_eq!(after(start + step), step);
    assert_eq!(after(start + step + Duration::from_nanos(1)), step * 2);
    let most = Duration::from_nanos(u64::MAX);
    let beyond = start.checked_add(Duration::from_secs(1 << 40)).expect("an Instant holds 2^40 seconds on");
    for at in [start + most - step, start + most - Duration::from_nanos(1), start + most, beyond] {
        let rounded = after(at);
        assert!(rounded >= most - step && rounded <= most, "{rounded:?}");
        assert_eq!(rounded.as_nanos() % step.as_nanos(), 0, "{rounded:?} is a whole step");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_wait_in_spawn_blocking_on_a_worker_is_tokios() {
    let (waited, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            tokio::task::spawn_blocking(|| {
                let start = Instant::now();
                let wait = tokio::time::timeout(LATE, sleep(Duration::from_millis(5)));
                tokio::runtime::Handle::current().block_on(wait).expect("the wait ended");
                (start.elapsed(), crate::time::queued_here())
            })
            .await
            .unwrap()
        })
    });
    assert!(waited >= Duration::from_millis(5) && waited < LATE, "{waited:?}");
    assert_eq!(queued, (0, 0), "nothing is queued on the blocking thread");
}

#[cfg(target_os = "linux")]
#[test]
fn a_worker_whose_timer_cannot_be_set_gives_its_waits_to_tokios_timer() {
    let (backstops, gone, later) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let later = tokio::spawn(sleep(Duration::from_millis(40)));
            tokio::task::yield_now().await;
            let started = crate::time::backstops_here();
            crate::time::fail_timer_sets_here();
            // Sooner, so the timer is set again, and that fails.
            tokio::time::timeout(LATE, sleep(Duration::from_millis(5))).await.expect("the sooner wait ended");
            // Before the timer set earlier for the later wait goes off, which would also wake
            // the backstop task.
            let ended = crate::time::backstops_here();
            tokio::time::timeout(LATE, later).await.expect("the queued wait ended").unwrap();
            let gone = crate::time::queued_here();
            tokio::time::timeout(LATE, sleep(Duration::from_millis(1))).await.expect("a later wait ended");
            ((started, ended), gone, crate::time::queued_here())
        })
    });
    assert_eq!(gone.1, 0, "the queue is gone");
    assert_eq!(gone.0, later.0, "the later wait was not queued");
    // Its backstop task ended with it, and with that task the last hold on the `timerfd`.
    assert_eq!(backstops, (1, 0), "the queue's backstop task ended with it");
}

/// The reviewer's case: a task on a worker waits on a wait another thread can reach, which that
/// thread moves sooner. As with Tokio's, the task is woken at the new deadline.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_a_task_on_a_worker_waits_on_reset_sooner_on_another_thread_ends_at_its_new_deadline() {
    let (waited, queued) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let shared = Arc::new(std::sync::Mutex::new(Box::pin(sleep(Duration::from_secs(3600)))));
            let polled = shared.clone();
            let task = tokio::spawn(std::future::poll_fn(move |cx| polled.lock().unwrap().as_mut().poll(cx)));
            tokio::task::yield_now().await;
            assert_eq!(crate::time::queued_here().1, 1, "the task's wait is queued");
            let start = Instant::now();
            let deadline = start + Duration::from_millis(20);
            std::thread::spawn(move || shared.lock().unwrap().as_mut().reset(deadline)).join().unwrap();
            task.await.unwrap();
            (start.elapsed(), crate::time::queued_here().1)
        }))
    });
    assert!(waited >= Duration::from_millis(20) && waited < LATE, "{waited:?}");
    assert_eq!(queued, 0, "the worker let go of the wait and queued it again, then ended it");
}

/// As above, with the worker parked when the other thread moves the wait: nothing else would
/// wake it until its timer, set an hour off, goes off, so its backstop task must be woken.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_reset_sooner_on_another_thread_while_its_worker_is_parked_ends_at_its_new_deadline() {
    let waited = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let shared = Arc::new(std::sync::Mutex::new(Box::pin(sleep(Duration::from_secs(3600)))));
            let polled = shared.clone();
            let task = tokio::spawn(std::future::poll_fn(move |cx| polled.lock().unwrap().as_mut().poll(cx)));
            tokio::task::yield_now().await;
            assert_eq!(crate::time::queued_here().1, 1, "the task's wait is queued");
            let start = Instant::now();
            // Not joined: the worker parks on the task meanwhile.
            let resetter = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(10));
                shared.lock().unwrap().as_mut().reset(Instant::now() + Duration::from_millis(20));
            });
            task.await.unwrap();
            let waited = start.elapsed();
            resetter.join().unwrap();
            waited
        }))
    });
    // 30 ms as moved; without the wake the worker would sleep until a timer far off.
    assert!(waited >= Duration::from_millis(30) && waited < Duration::from_secs(1), "{waited:?}");
}

/// A wait first polled under another Tokio runtime entered on a worker's thread is that
/// runtime's, and starts no queue on the worker.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_under_another_runtime_on_a_workers_thread_is_tokios_and_starts_no_queue() {
    let (waited, queued) = on_a_worker(|| {
        let _worker = worker_runtime();
        let other = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        other.block_on(async {
            let start = Instant::now();
            tokio::time::timeout(LATE, sleep(Duration::from_millis(5))).await.expect("the wait ended");
            (start.elapsed(), crate::time::queued_here())
        })
    });
    assert!(waited >= Duration::from_millis(5) && waited < LATE, "{waited:?}");
    assert_eq!(queued, (0, 0), "nothing is queued on the worker");
}

/// As above for an interval another thread starts again, and moved later: the task is woken
/// for the new tick, not the old one.
#[cfg(target_os = "linux")]
#[test]
fn an_interval_a_task_on_a_worker_ticks_on_reset_on_another_thread_ticks_at_its_new_time() {
    let (sooner, later) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut got = Vec::new();
            for (first, moved) in [(3_600_000, 20), (30, 120)] {
                let start = Instant::now();
                let every = interval_at(start + Duration::from_millis(first), Duration::from_secs(3600));
                let shared = Arc::new(std::sync::Mutex::new(every));
                let polled = shared.clone();
                let task = tokio::spawn(std::future::poll_fn(move |cx| polled.lock().unwrap().poll_tick(cx)));
                tokio::task::yield_now().await;
                assert_eq!(crate::time::queued_here().1, 1, "the task's tick is queued");
                let due = start + Duration::from_millis(moved);
                std::thread::spawn(move || shared.lock().unwrap().reset_at(due)).join().unwrap();
                let tick = task.await.unwrap();
                got.push((tick == due, Instant::now() >= due));
            }
            (got[0], got[1])
        }))
    });
    assert_eq!(sooner, (true, true), "moved sooner, it ticked at its new time");
    assert_eq!(later, (true, true), "moved later, it ticked at its new time and not before");
}

#[cfg(target_os = "linux")]
#[test]
fn a_queued_wait_reset_on_another_thread_ends_there_at_its_new_deadline_and_its_worker_lets_it_go() {
    let (waited, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let mut wait = Box::pin(sleep(Duration::from_secs(3600)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            assert_eq!(crate::time::queued_here().1, 1);
            let waited = std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
                runtime.block_on(async {
                    let start = Instant::now();
                    wait.as_mut().reset(start + Duration::from_millis(20));
                    assert_eq!(wait.deadline(), start + Duration::from_millis(20));
                    tokio::time::timeout(LATE, wait.as_mut()).await.expect("the reset wait ended");
                    start.elapsed()
                })
            })
            .join()
            .unwrap();
            // The worker lets go of the wait it queued at its next park.
            tokio::time::sleep(Duration::from_millis(5)).await;
            (waited, crate::time::queued_here().1)
        })
    });
    assert!(waited >= Duration::from_millis(20) && waited < LATE, "{waited:?}");
    assert_eq!(queued, 0, "the worker let go of the wait reset elsewhere");
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_timeout_ends_a_future_that_spends_the_tasks_whole_budget_at_each_poll() {
    let (cut, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            // The worker's queue first: starting one makes its timer, which the first in a
            // process has taken 25 ms to do, and a wait found over once the queue has started
            // is not queued.
            tokio::time::timeout(LATE, sleep(Duration::from_millis(1))).await.expect("the first wait ended");
            let before = crate::time::queued_here().0;
            let start = Instant::now();
            // Never ready, and out of budget each time it returns: the timeout looks at its
            // deadline outside the budget, or it would never end.
            let spend = async {
                loop {
                    tokio::task::coop::consume_budget().await;
                }
            };
            let cut = tokio::time::timeout(LATE, timeout(Duration::from_millis(5), spend)).await;
            let queued = crate::time::queued_here().0 - before;
            (cut.map(|cut| cut.is_err() && start.elapsed() >= Duration::from_millis(5)), queued)
        })
    });
    assert_eq!(cut, Ok(true), "the timeout ended the future at its deadline");
    assert!(queued >= 1, "its wait was queued on the worker: {queued}");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_handler_on_a_served_per_core_worker_waits_in_the_workers_queue() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let routes = crate::router::Table::new().route(
        "/wait",
        crate::router::get(|| async {
            let start = Instant::now();
            sleep(Duration::from_millis(100)).await;
            let waited = start.elapsed() >= Duration::from_millis(100);
            let (queued, left) = crate::time::queued_here();
            let name = std::thread::current().name().unwrap_or_default().to_owned();
            format!("{name} {} {queued} {left} {waited}", crate::time::started_here())
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let app = crate::App::new(crate::Routes::from(routes)).per_core();
    let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET /wait HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    let mut answer = String::new();
    tokio::time::timeout(LATE, stream.read_to_string(&mut answer)).await.unwrap().unwrap();
    stop.send(()).unwrap();
    tokio::time::timeout(LATE, server).await.unwrap().unwrap().unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let body: Vec<&str> = answer.rsplit("\r\n\r\n").next().unwrap().split(' ').collect();
    let [name, started, queued, left, waited] = body[..] else { panic!("{answer}") };
    assert!(name.starts_with("corten-core-"), "served on a per-core worker: {answer}");
    assert_eq!((started, left, waited), ("true", "0", "true"), "{answer}");
    assert!(queued.parse::<u64>().unwrap() >= 1, "the wait was queued on the worker: {answer}");
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_per_core_worker_starts_its_queue_at_its_first_wait() {
    // A pool of its own, as `serve` starts one, so no other test has waited on its worker.
    let pool = crate::app::WorkerPool::start(1, |_| crate::app::WorkerPool::runtime()).unwrap();
    let worker = pool.handles[0].clone();
    let idle = worker.spawn(async {
        tokio::task::yield_now().await;
        (crate::time::started_here(), crate::time::queued_here())
    });
    // A worker that has not waited has no queue, and so no timer or backstop task.
    assert_eq!(idle.await.unwrap(), (false, (0, 0)));
    let waited = worker.spawn(async {
        let before = crate::time::started_here();
        let start = Instant::now();
        sleep(Duration::from_millis(100)).await;
        (before, crate::time::started_here(), crate::time::queued_here(), start.elapsed())
    });
    let (before, after, queued, waited) = tokio::time::timeout(LATE, waited).await.unwrap().unwrap();
    assert_eq!((before, after, queued), (false, true, (1, 0)), "the first wait started the queue it waited in");
    assert!(waited >= Duration::from_millis(100) && waited < LATE, "{waited:?}");
    drop(pool);
}

/// Waits on a worker whose timer never goes off: only its park hooks can end them.
#[cfg(target_os = "linux")]
#[test]
fn a_due_wait_ends_at_the_workers_next_park_without_its_timer() {
    let ended = on_a_worker(|| {
        worker_runtime().block_on(async {
            crate::time::quiet_timer_here();
            // Far enough off that the thread is not kept from its first poll until then.
            let wait = tokio::spawn(sleep(Duration::from_millis(100)));
            tokio::task::yield_now().await;
            assert_eq!(crate::time::queued_here().1, 1, "the wait is queued");
            // No Tokio timer is set, so the worker's park ends only by its hooks or by this wake
            // from another thread, seconds on. Should the wake end it, this task is polled before
            // the wait's, and the wake wins.
            let (wake, woken) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                std::thread::sleep(LATE);
                let _ = wake.send(());
            });
            // The deadline passes while the worker runs; then it has nothing to run and parks, and
            // its park hook ends the wait.
            std::thread::sleep(Duration::from_millis(150));
            tokio::select! {
                biased;
                _ = wait => true,
                _ = woken => false,
            }
        })
    });
    assert!(ended, "the park hook ended the due wait");
}

#[cfg(target_os = "linux")]
#[test]
fn a_due_wait_ends_when_the_worker_wakes_without_its_timer() {
    let ended = on_a_worker(|| {
        worker_runtime().block_on(async {
            crate::time::quiet_timer_here();
            // Far enough off that the thread is not kept from its first poll until then.
            let wait = tokio::spawn(sleep(Duration::from_millis(100)));
            tokio::task::yield_now().await;
            assert_eq!(crate::time::queued_here().1, 1, "the wait is queued");
            // The worker parks before the deadline, with no Tokio timer set, and a wake from
            // another thread ends its park after the deadline: its unpark hook ends the wait,
            // whose task runs before this one is polled again after a yield, which runs no hooks.
            let (wake, woken) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                let _ = wake.send(());
            });
            woken.await.unwrap();
            tokio::task::yield_now().await;
            wait.is_finished()
        })
    });
    assert!(ended, "the unpark hook ended the due wait");
}

#[cfg(target_os = "linux")]
#[test]
fn a_dropped_wait_leaves_the_queue_and_the_timer_is_set_later_before_the_worker_parks() {
    let (armed, far, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let near = tokio::spawn(sleep(Duration::from_millis(5)));
            let far = Instant::now() + Duration::from_millis(500);
            let _far = tokio::spawn(sleep_until(far));
            tokio::task::yield_now().await;
            near.abort();
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
            // The worker parks on Tokio's timer, so its park hook runs with the near wait gone.
            tokio::time::sleep(Duration::from_millis(20)).await;
            (crate::time::armed_here(), far, crate::time::queued_here().1)
        })
    });
    assert_eq!(queued, 1, "the dropped wait left the queue");
    assert!(armed.is_some_and(|armed| armed >= far.into_std()), "the timer is set for the far wait: {armed:?}");
}

/// A wait due no sooner than the timer is set to go off is queued without reading the clock, and
/// one the queue has ended is found ended without reading it: the clock is read as a wait is
/// made, for its deadline, and by the looks that end waits.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_behind_the_timers_step_is_queued_and_found_ended_without_reading_the_clock() {
    let (queueing, woken, ending, ended) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            // The worker's queue first: starting one can take tens of milliseconds.
            sleep(Duration::from_millis(1)).await;
            // Sets the timer, for a step every wait below is due after.
            let _sooner = tokio::spawn(sleep(Duration::from_millis(50)));
            tokio::task::yield_now().await;
            let (count, waker) = counted();
            let mut waits: Vec<_> = (0..100).map(|_| Box::pin(sleep(Duration::from_millis(100)))).collect();
            let before = crate::time::clock_reads_here();
            assert!(waits.iter_mut().all(|wait| poll_with(wait.as_mut(), &waker).is_pending()));
            let queueing = crate::time::clock_reads_here() - before;
            assert_eq!(crate::time::queued_here().1, 101);
            // Tokio's timer: the worker parks, and its own timer ends the waits.
            tokio::time::sleep(Duration::from_millis(300)).await;
            let woken = count.0.load(SeqCst);
            let before = crate::time::clock_reads_here();
            let ended = waits.iter_mut().map(|wait| poll_with(wait.as_mut(), &waker)).filter(Poll::is_ready).count();
            (queueing, woken, crate::time::clock_reads_here() - before, ended)
        }))
    });
    assert_eq!(queueing, 0, "queued behind the timer's step, no wait read the clock");
    assert_eq!((woken, ended), (100, 100), "every wait was woken and had ended");
    assert_eq!(ending, 0, "found ended, no wait read the clock");
}

/// A wait more than 204.8 ms off (4,096 steps) waits in the queue's heap, and is filed by its
/// step once a look finds it that close; it ends after its deadline all the same.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_far_off_waits_in_the_heap_until_it_is_near_and_ends_after_its_deadline() {
    let (first, both, near, waited) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let start = Instant::now();
            let mut far = Box::pin(sleep(Duration::from_millis(400)));
            assert!(poll_with(far.as_mut(), &Waker::noop().clone()).is_pending());
            let first = crate::time::filed_here();
            let mut soon = Box::pin(sleep(Duration::from_millis(250)));
            assert!(poll_with(soon.as_mut(), &Waker::noop().clone()).is_pending());
            let both = crate::time::filed_here();
            // Its look comes 150 ms before the far wait is due.
            soon.await;
            let near = crate::time::filed_here();
            far.await;
            (first, both, near, start.elapsed())
        }))
    });
    assert_eq!(first, (0, 1), "400 ms off, the wait is in the heap");
    // The second is in the heap too: the steps count from the queue's last look, at its start.
    assert_eq!(both.0 + both.1, 2, "{both:?}");
    assert_eq!(near, (1, 0), "150 ms off, the wait is filed by its step");
    assert!(waited >= Duration::from_millis(400) && waited < LATE, "{waited:?}");
}

/// After a quiet longer than the steps a queue files waits by, a wait is still filed by its step:
/// with nothing waiting, the steps count from when it is queued.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_queued_after_a_long_quiet_is_filed_by_its_step() {
    let filed = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            sleep(Duration::from_millis(1)).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let mut wait = Box::pin(sleep(Duration::from_millis(10)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            let filed = crate::time::filed_here();
            wait.await;
            filed
        }))
    });
    assert_eq!(filed, (1, 0));
}

/// The waits due by one step end in the order they were queued, and dropping the first, the last
/// or one between them leaves the others to end.
#[cfg(target_os = "linux")]
#[test]
fn waits_due_by_one_step_end_in_the_order_queued_whichever_of_them_are_dropped() {
    let (order, left) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let order = Arc::new(std::sync::Mutex::new(Vec::new()));
            let deadline = Instant::now() + Duration::from_millis(50);
            let tasks: Vec<_> = (0..7)
                .map(|n| {
                    let order = order.clone();
                    tokio::spawn(async move {
                        sleep_until(deadline).await;
                        order.lock().unwrap().push(n);
                    })
                })
                .collect();
            tokio::task::yield_now().await;
            assert_eq!(crate::time::filed_here(), (7, 0), "all seven are filed by the one step");
            for dropped in [0, 3, 6] {
                tasks[dropped].abort();
            }
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
            let left = crate::time::queued_here().1;
            for task in tasks {
                let _ = task.await;
            }
            let order = order.lock().unwrap().clone();
            (order, left)
        }))
    });
    assert_eq!(left, 4, "the dropped waits left the queue");
    assert_eq!(order, [1, 2, 4, 5]);
}

/// A queued wait moved between a deadline near enough to be filed by its step and one far enough
/// off for the heap is kept where its new deadline puts it.
#[cfg(target_os = "linux")]
#[test]
fn a_queued_wait_moved_far_off_or_near_is_kept_where_its_new_deadline_puts_it() {
    let (made, far, near, gone, waited) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut wait = Box::pin(sleep(Duration::from_millis(50)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            let made = crate::time::filed_here();
            wait.as_mut().reset(Instant::now() + Duration::from_secs(3600));
            let far = crate::time::filed_here();
            let start = Instant::now();
            wait.as_mut().reset(start + Duration::from_millis(20));
            let near = crate::time::filed_here();
            wait.as_mut().await;
            let waited = start.elapsed();
            let mut other = Box::pin(sleep(Duration::from_secs(3600)));
            assert!(poll_with(other.as_mut(), &Waker::noop().clone()).is_pending());
            drop(other);
            (made, far, near, crate::time::filed_here(), waited)
        }))
    });
    assert_eq!((made, far, near, gone), ((1, 0), (0, 1), (1, 0), (0, 0)));
    assert!(waited >= Duration::from_millis(20) && waited < LATE, "{waited:?}");
}

/// A wait already due when it is first polled, behind a timer that has gone off with its look
/// still to come, is queued without reading the clock and ends at that look.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_already_due_behind_a_timer_that_has_gone_off_ends_at_the_look_it_brings() {
    let (reads, queued, ended) = on_a_worker(|| {
        worker_runtime().block_on(async {
            // The worker's queue first: starting one can take longer than the wait below.
            tokio::time::timeout(LATE, sleep(Duration::from_millis(1))).await.expect("the first wait ended");
            let due = tokio::spawn(sleep(Duration::from_millis(5)));
            tokio::task::yield_now().await;
            // The timer goes off while the worker cannot look.
            std::thread::sleep(Duration::from_millis(20));
            let before = crate::time::clock_reads_here();
            let mut over = Box::pin(sleep_until(Instant::now() - Duration::from_millis(1)));
            assert!(poll_with(over.as_mut(), &Waker::noop().clone()).is_pending());
            let reads = crate::time::clock_reads_here() - before;
            let queued = crate::time::queued_here().1;
            let ended = tokio::time::timeout(LATE, async {
                over.await;
                due.await.unwrap();
            })
            .await
            .is_ok();
            (reads, queued, ended)
        })
    });
    assert_eq!((reads, queued), (0, 2), "queued behind the timer without reading the clock");
    assert!(ended, "the look the timer brought ended both");
}

/// Waits of many lengths, queued over longer than the steps a queue files waits by come round
/// in, each end after their deadline.
#[cfg(target_os = "linux")]
#[test]
fn waits_end_after_their_deadlines_as_the_steps_come_round() {
    let (ended, left) = on_a_worker(|| {
        worker_runtime().block_on(within_late(async {
            let mut tasks = Vec::new();
            for round in 0..30u64 {
                for n in 0..20u64 {
                    tasks.push(tokio::spawn(async move {
                        // 0.05 to 260 ms: by step and, past 204.8 ms, by way of the heap.
                        let wait = Duration::from_micros(50 + ((round * 20 + n) * 104_729) % 260_000);
                        let start = Instant::now();
                        sleep(wait).await;
                        start.elapsed() >= wait
                    }));
                }
                sleep(Duration::from_millis(10)).await;
            }
            let mut ended = 0;
            for task in tasks {
                ended += usize::from(task.await.unwrap());
            }
            (ended, crate::time::queued_here().1)
        }))
    });
    assert_eq!((ended, left), (600, 0), "every wait ended after its deadline, and none is left");
}

/// A worker too busy to park, whose timer brings no look, ends its due waits as a later wait is
/// queued, by the reading of the clock that wait took for its deadline, and not while it last
/// looked under a millisecond ago.
#[cfg(target_os = "linux")]
#[test]
fn a_busy_worker_ends_its_due_waits_as_a_later_wait_is_queued() {
    let (soon, reads, woken, ended, left) = on_a_worker(|| {
        worker_runtime().block_on(async {
            // The worker's queue first: starting one can take longer than the waits below.
            tokio::time::timeout(LATE, sleep(Duration::from_millis(1))).await.expect("the first wait ended");
            // From here the timer never goes off, and this task gives the worker no park.
            crate::time::quiet_timer_here();
            let (count, waker) = counted();
            let mut due = Box::pin(sleep(Duration::from_millis(3)));
            assert!(poll_with(due.as_mut(), &waker).is_pending());
            let mut other = Box::pin(sleep(Duration::from_millis(500)));
            assert!(poll_with(other.as_mut(), &Waker::noop().clone()).is_pending());
            let soon = count.0.load(SeqCst);
            std::thread::sleep(Duration::from_millis(6));
            let before = crate::time::clock_reads_here();
            let mut later = Box::pin(sleep(Duration::from_millis(500)));
            assert!(poll_with(later.as_mut(), &Waker::noop().clone()).is_pending());
            let reads = crate::time::clock_reads_here() - before;
            let woken = count.0.load(SeqCst);
            let ended = poll_with(due.as_mut(), &waker).is_ready();
            (soon, reads, woken, ended, crate::time::queued_here().1)
        })
    });
    assert_eq!(soon, 0, "not due, the first wait was not woken");
    assert_eq!(reads, 0, "the queue read no clock to look");
    assert_eq!((woken, ended), (1, true), "the later wait's queueing ended the due one");
    assert_eq!(left, 2, "the two waits not yet due are still queued");
}

/// A test's paused clock moved ahead of the system's, on a worker: a wait made for a duration
/// counts it on the system's clock, as the worker's queue does. Were its deadline read from the
/// paused clock, the queue would take that reading for the time: the wait queued before would
/// end 50 ms early (a debug build panicked at its next poll), and the wait made after would end
/// only when the system's clock had made up the 100 ms as well.
#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_paused_clock_moved_ahead_ends_no_wait_early_and_holds_none_back() {
    let (woken, ahead, first, second) = on_a_worker_within_late(|| {
        worker_runtime().block_on(async {
            tokio::time::pause();
            let start = std::time::Instant::now();
            let (count, waker) = counted();
            let mut first = pin!(sleep(Duration::from_millis(50)));
            assert!(poll_with(first.as_mut(), &waker).is_pending(), "the first wait is queued");
            tokio::time::advance(Duration::from_millis(100)).await;
            let mut second = pin!(sleep(Duration::from_millis(500)));
            let ahead = second.deadline().into_std().saturating_duration_since(std::time::Instant::now());
            assert!(poll_with(second.as_mut(), &waker).is_pending(), "the second wait is queued");
            assert!(poll_with(first.as_mut(), &waker).is_pending(), "the first wait has not ended early");
            let woken = count.0.load(SeqCst);
            first.await;
            let first = start.elapsed();
            second.await;
            (woken, ahead, first, start.elapsed())
        })
    });
    assert_eq!(woken, 0, "queueing the second wait ended nothing");
    assert!(ahead <= Duration::from_millis(500), "due its own length on, not the paused clock's lead later: {ahead:?}");
    assert!(first >= Duration::from_millis(50) && first < LATE, "{first:?}");
    assert!(second >= Duration::from_millis(500) && second < LATE, "{second:?}");
}

/// As `on_a_worker`, failed if `body` has not returned within `LATE` of the system's clock: a
/// wait nothing ends fails the test rather than hanging it. For a body that pauses its runtime's
/// clock, where `within_late`'s timeout, Tokio's, follows the paused clock and not the time. A
/// body that panics fails the test with its own panic.
#[cfg(target_os = "linux")]
fn on_a_worker_within_late<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    use std::sync::mpsc::RecvTimeoutError;
    let (done, returned) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || done.send(body()));
    match returned.recv_timeout(LATE) {
        Ok(value) => value,
        Err(RecvTimeoutError::Timeout) => panic!("the worker's body did not return within LATE"),
        // The sender went without sending: the body panicked, and that panic is the failure.
        Err(RecvTimeoutError::Disconnected) => match worker.join() {
            Err(panic) => std::panic::resume_unwind(panic),
            Ok(_) => panic!("the worker's body ended without its value"),
        },
    }
}

/// The rest of what reads the clock on a worker, under a paused clock moved an hour ahead of
/// the system's: an interval made there starts now and one reset to now ticks now, not an hour
/// on, and a queued wait has not ended before its deadline.
#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_paused_clock_moved_ahead_moves_no_interval_and_ends_no_queued_wait() {
    let hour = Duration::from_secs(3600);
    let (ended, started, again) = on_a_worker_within_late(move || {
        worker_runtime().block_on(async move {
            tokio::time::pause();
            let (_, waker) = counted();
            let mut wait = pin!(sleep(Duration::from_secs(2)));
            assert!(poll_with(wait.as_mut(), &waker).is_pending(), "the wait is queued");
            tokio::time::advance(hour).await;
            let ended = wait.is_elapsed();
            let made = std::time::Instant::now();
            let mut every = interval(hour);
            let started = every.tick().await.into_std().saturating_duration_since(made);
            every.reset_immediately();
            let again = every.tick().await.into_std().saturating_duration_since(made);
            (ended, started, again)
        })
    });
    assert!(!ended, "two seconds have not passed, whatever the paused clock reads");
    assert!(started < LATE, "the interval's first tick is due when it was made: {started:?}");
    assert!(again < LATE, "reset to now, its next tick is due then: {again:?}");
}

/// A worker timer's step and the steps a queue files waits by, in the nanoseconds a queue keeps
/// time in: 0.05 ms and 4,096 of them, 204.8 ms.
#[cfg(target_os = "linux")]
const STEP: u64 = 50_000;
#[cfg(target_os = "linux")]
const NEAR: u64 = 4_096;

/// What a look that ends no wait gives.
#[cfg(target_os = "linux")]
const NOTHING: [usize; 0] = [];

/// A waker that writes down which wait it was given to, in the order they are woken.
#[cfg(target_os = "linux")]
struct Named(usize, Arc<std::sync::Mutex<Vec<usize>>>);

#[cfg(target_os = "linux")]
impl Wake for Named {
    fn wake(self: Arc<Self>) {
        self.1.lock().unwrap().push(self.0);
    }
}

/// A worker's queue driven with made-up times, each wait named by the order it was filed in.
#[cfg(target_os = "linux")]
struct Ring {
    queue: crate::time::Driven,
    places: Vec<u32>,
    ended: Arc<std::sync::Mutex<Vec<usize>>>,
}

#[cfg(target_os = "linux")]
impl Ring {
    fn start() -> Ring {
        Ring { queue: crate::time::Driven::start(), places: Vec::new(), ended: Arc::default() }
    }

    /// Files a wait due at `at`: its name.
    fn file(&mut self, at: u64) -> usize {
        let name = self.places.len();
        self.places.push(self.queue.file(at, &Waker::from(Arc::new(Named(name, self.ended.clone())))));
        name
    }

    /// Takes the wait out: whether it was still waiting.
    fn cancel(&mut self, name: usize) -> bool {
        self.queue.cancel(self.places[name])
    }

    /// The waits a look at `now` ends, in the order it ends them.
    fn look(&mut self, now: u64) -> Vec<usize> {
        self.queue.look(now);
        std::mem::take(&mut *self.ended.lock().unwrap())
    }

    fn next(&self) -> Option<u64> {
        self.queue.next()
    }

    fn filed(&self) -> (usize, usize) {
        self.queue.filed()
    }
}

/// Runs `body` with a queue to drive, under a runtime for the queue's `timerfd`.
#[cfg(target_os = "linux")]
fn driven(body: impl FnOnce(&mut Ring) + Send + 'static) {
    on_a_worker(|| {
        worker_runtime().block_on(async {
            let mut ring = Ring::start();
            body(&mut ring);
            ring.queue.close();
        });
    });
}

/// A look ends each wait whose deadline is no later than its time and no other, to the
/// nanosecond, at both ends of a step: a step's waits that are not yet due stay for a later look.
#[cfg(target_os = "linux")]
#[test]
fn a_look_ends_the_waits_due_by_its_time_and_no_other_at_each_end_of_a_step() {
    driven(|ring| {
        let on_one = ring.file(STEP);
        let after_one = ring.file(STEP + 1);
        let before_two = ring.file(2 * STEP - 1);
        let on_two = ring.file(2 * STEP);
        let after_two = ring.file(2 * STEP + 1);
        let first = ring.file(1);
        assert_eq!((ring.filed(), ring.next()), ((6, 0), Some(1)));
        assert_eq!(ring.look(0), NOTHING);
        assert_eq!(ring.look(1), [first]);
        assert_eq!(ring.look(STEP - 1), NOTHING);
        assert_eq!((ring.look(STEP), ring.next()), (vec![on_one], Some(2)), "a wait due on a step ends at the step");
        assert_eq!(ring.look(STEP + 1), [after_one], "one of the step under way that is due, and not the two that are not");
        assert_eq!(ring.look(2 * STEP - 2), NOTHING);
        assert_eq!(ring.look(2 * STEP - 1), [before_two]);
        assert_eq!((ring.look(2 * STEP), ring.next()), (vec![on_two], Some(3)));
        assert_eq!((ring.look(2 * STEP + 1), ring.next()), (vec![after_two], None));
        assert_eq!(ring.filed(), (0, 0));
    });
}

/// A look that comes several steps on ends their waits soonest step first, and a step's waits in
/// the order they were filed.
#[cfg(target_os = "linux")]
#[test]
fn a_late_look_ends_the_steps_it_passed_in_order_and_each_steps_waits_as_filed() {
    driven(|ring| {
        let five = ring.file(5 * STEP);
        let three = ring.file(3 * STEP);
        let in_five = ring.file(5 * STEP - 10);
        let in_three = ring.file(3 * STEP - 1);
        let eight = ring.file(7 * STEP + 1);
        assert_eq!(ring.next(), Some(3));
        assert_eq!(ring.look(6 * STEP), [three, in_three, five, in_five]);
        assert_eq!((ring.next(), ring.filed()), (Some(8), (1, 0)));
        assert_eq!(ring.look(8 * STEP), [eight]);
    });
}

/// A wait 4,095 steps from the queue's cursor is filed by its step and one 4,096 steps off waits
/// in the heap, until a look brings the cursor within 4,096 steps of it. The steps past 4,095
/// come round to the slots the cursor has left, and end in their own turn.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_is_filed_by_its_step_within_4096_steps_of_the_cursor_and_the_slots_come_round() {
    driven(|ring| {
        let last = ring.file((NEAR - 1) * STEP);
        assert_eq!(ring.filed(), (1, 0), "4,095 steps off: by its step");
        let over = ring.file((NEAR - 1) * STEP + 1);
        let round = ring.file(NEAR * STEP);
        assert_eq!(ring.filed(), (1, 2), "4,096 steps off, to the nanosecond: in the heap");
        assert_eq!(ring.next(), Some(NEAR - 1));
        // The first look puts the cursor at step 1: step 4,096 is 4,095 from it, in the slot of step 0.
        assert_eq!((ring.look(0), ring.filed()), (vec![], (3, 0)));
        let further = ring.file((NEAR + 1) * STEP);
        let further_first = ring.file(NEAR * STEP + 1);
        assert_eq!(ring.filed(), (3, 2), "step 4,097 is 4,096 from the cursor");
        assert_eq!((ring.look(STEP - 1), ring.filed()), (vec![], (3, 2)), "the cursor has not moved");
        assert_eq!((ring.look(STEP), ring.filed()), (vec![], (5, 0)), "the cursor is at step 2");
        // Steps 4,096 and 4,097 are in the slots before the cursor's; step 4,095 is still the soonest.
        assert_eq!(ring.next(), Some(NEAR - 1));
        assert_eq!(ring.look((NEAR - 1) * STEP - 1), NOTHING);
        assert_eq!((ring.look((NEAR - 1) * STEP), ring.next()), (vec![last], Some(NEAR)));
        assert_eq!(ring.look((NEAR - 1) * STEP + 1), [over]);
        assert_eq!((ring.look(NEAR * STEP), ring.next()), (vec![round], Some(NEAR + 1)));
        assert_eq!(ring.look(NEAR * STEP + 1), [further_first]);
        assert_eq!((ring.look((NEAR + 1) * STEP), ring.next()), (vec![further], None));
        assert_eq!(ring.filed(), (0, 0));
    });
}

/// The step under way holds waits of three kinds: those due before it that were filed late, those
/// due within it, and those due as it ends. A look within the step ends the ones that are due,
/// in the order filed, and leaves the rest; the furthest step filed is in the slot just behind.
#[cfg(target_os = "linux")]
#[test]
fn the_step_under_way_holds_waits_due_before_it_and_within_it_and_a_look_ends_only_the_due() {
    driven(|ring| {
        let at = 10_000 * STEP + 7;
        // The cursor is at step 10,001, in slot 1,809.
        assert_eq!(ring.look(at), NOTHING);
        let long_due = ring.file(3 * STEP);
        let due = ring.file(at);
        let next_nanosecond = ring.file(at + 1);
        let on_the_step = ring.file(10_001 * STEP);
        let after_the_step = ring.file(10_001 * STEP + 1);
        let furthest = ring.file((10_001 + NEAR - 1) * STEP);
        let beyond = ring.file((10_001 + NEAR) * STEP);
        assert_eq!((ring.filed(), ring.next()), ((6, 1), Some(10_001)));
        assert_eq!(ring.look(at), [long_due, due]);
        assert_eq!(ring.look(at + 1), [next_nanosecond]);
        assert_eq!(ring.look(10_001 * STEP - 1), NOTHING);
        // The cursor moves to step 10,002, and the wait in the heap is 4,095 steps from it: it is
        // filed in the slot the cursor has just left.
        assert_eq!((ring.look(10_001 * STEP), ring.filed()), (vec![on_the_step], (3, 0)));
        assert_eq!(ring.next(), Some(10_002));
        assert_eq!((ring.look(10_001 * STEP + 1), ring.next()), (vec![after_the_step], Some(10_001 + NEAR - 1)));
        assert_eq!(ring.look((10_001 + NEAR - 1) * STEP - 1), NOTHING);
        assert_eq!((ring.look((10_001 + NEAR) * STEP), ring.next()), (vec![furthest, beyond], None));
    });
}

/// A wait taken out of a step leaves the step's others to end in the order filed, whether it was
/// the first, the last, one between or the only one, and one filed late under the cursor's step
/// is taken out of that step.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_taken_out_of_its_step_leaves_the_others_to_end_as_filed() {
    driven(|ring| {
        let first = ring.file(3 * STEP);
        let second = ring.file(3 * STEP - 5);
        let third = ring.file(3 * STEP - 9);
        let alone = ring.file(4 * STEP);
        let later = ring.file(9 * STEP);
        assert!(ring.cancel(first));
        assert_eq!(ring.next(), Some(3));
        let fourth = ring.file(3 * STEP - 1);
        let fifth = ring.file(3 * STEP - 2);
        assert!(ring.cancel(third) && ring.cancel(fifth), "one between, and the last");
        assert!(ring.cancel(alone) && !ring.cancel(alone), "the only one of its step, and not twice");
        assert_eq!((ring.filed(), ring.next()), ((3, 0), Some(3)));
        assert_eq!((ring.look(3 * STEP), ring.next()), (vec![second, fourth], Some(9)));
        assert!(!ring.cancel(second), "it has ended");
        assert!(ring.cancel(later));
        assert_eq!((ring.next(), ring.filed()), (None, (0, 0)));
        // The cursor is at step 21: a wait due before it is filed under that step.
        assert_eq!(ring.look(20 * STEP), NOTHING);
        let late = ring.file(2 * STEP);
        let on_the_step = ring.file(21 * STEP);
        assert_eq!(ring.next(), Some(21));
        assert!(ring.cancel(late));
        assert_eq!((ring.look(20 * STEP + 1), ring.next()), (vec![], Some(21)));
        assert_eq!((ring.look(21 * STEP), ring.filed()), (vec![on_the_step], (0, 0)));
    });
}

/// A wait taken out of the heap leaves the others to come near and end soonest first, whether it
/// was the soonest, the furthest, one between or the one filed last.
#[cfg(target_os = "linux")]
#[test]
fn a_wait_taken_out_of_the_heap_leaves_the_others_to_end_soonest_first() {
    driven(|ring| {
        let steps = [9_000, 5_000, 7_000, 6_000, 8_000, 5_500];
        let far: Vec<usize> = steps.iter().map(|step| ring.file(step * STEP)).collect();
        let after_soonest = ring.file(5_000 * STEP + 3);
        assert_eq!((ring.filed(), ring.next()), ((0, 7), Some(5_000)));
        assert!(ring.cancel(far[1]), "the soonest");
        assert_eq!(ring.next(), Some(5_001));
        assert!(ring.cancel(far[3]) && ring.cancel(far[0]), "one between, and the furthest");
        let last = ring.file(9_500 * STEP);
        assert!(ring.cancel(last) && !ring.cancel(last), "the one filed last, and not twice");
        assert_eq!((ring.filed(), ring.next()), ((0, 4), Some(5_001)));
        // The cursor is at step 906, 4,095 steps short of the soonest: it is filed by its step.
        assert_eq!((ring.look(905 * STEP), ring.filed()), (vec![], (1, 3)));
        assert!(ring.cancel(after_soonest), "by then in a step");
        assert_eq!(ring.next(), Some(5_500));
        // The cursor is at step 5,500: the three left are within 4,096 steps of it.
        assert_eq!((ring.look(5_500 * STEP - 1), ring.filed()), (vec![], (3, 0)));
        assert_eq!((ring.look(5_500 * STEP), ring.next()), (vec![far[5]], Some(7_000)));
        assert_eq!((ring.look(8_000 * STEP), ring.next()), (vec![far[2], far[4]], None));
        assert_eq!(ring.filed(), (0, 0));
    });
}
