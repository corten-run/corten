//! `corten::time`: on a per-core worker waits are the worker's own and end after their deadline;
//! anywhere else they are Tokio's, paused clock included. Margins are seconds: how late a wait
//! ends under load is measured, not tested here.
use crate::time::{sleep, sleep_until, timeout, Instant, Sleep};
use std::future::Future;
use std::pin::{pin, Pin};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

const _: () = {
    const fn send<T: Send>() {}
    send::<Sleep>();
};

/// Long enough that a wait which ended this much late was not ended by its own deadline.
const LATE: Duration = Duration::from_secs(5);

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

/// A wake counter for polling a wait by hand.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, SeqCst);
    }
}

fn counted() -> (Arc<Count>, Waker) {
    let count = Arc::new(Count::default());
    (count.clone(), Waker::from(count))
}

/// Polls `future` once with `waker`.
fn poll_with<F: Future + ?Sized>(future: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

/// Runs `body` on a thread marked as a per-core worker's, with the workers' runtime.
#[cfg(target_os = "linux")]
fn on_a_worker<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(move || {
        crate::time::on_worker_thread();
        body()
    })
    .join()
    .expect("the worker's body returned")
}

#[cfg(target_os = "linux")]
fn worker_runtime() -> tokio::runtime::Runtime {
    crate::app::WorkerPool::runtime().unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_waits_are_queued_there_and_end_after_their_deadlines() {
    let (late, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let mut late = Vec::new();
            for n in 0..20u64 {
                let wait = Duration::from_micros(1_300 + n * 97);
                let start = Instant::now();
                sleep(wait).await;
                late.push(start.elapsed().checked_sub(wait).expect("never before the deadline"));
            }
            (late, crate::time::queued_here())
        })
    });
    assert_eq!(queued, (20, 0), "each was queued on the worker, and left it");
    assert!(late.iter().all(|late| *late < LATE), "{late:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn many_waits_on_a_worker_end_after_their_deadlines_and_dropped_ones_leave_the_queue() {
    let (ended, queued) = on_a_worker(|| {
        worker_runtime().block_on(async {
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
        })
    });
    assert_eq!(ended, 300, "every wait ended after its deadline, every cut one was cut");
    // Each cut task queued its wait and its timeout; each other task its wait.
    assert_eq!(queued, (400, 0), "all were queued, and none is left");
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
            sleep(Duration::from_millis(5)).await;
            start.elapsed()
        })
    });
    assert!(waited >= Duration::from_millis(5) && waited < LATE, "{waited:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_a_queued_wait_moved_later_or_earlier_ends_at_its_new_deadline() {
    let (later, earlier) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let start = Instant::now();
            let mut wait = pin!(sleep(Duration::from_millis(5)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            wait.as_mut().reset(start + Duration::from_millis(30));
            wait.as_mut().await;
            let later = start.elapsed();
            let start = Instant::now();
            let mut wait = pin!(sleep(Duration::from_secs(3600)));
            assert!(poll_with(wait.as_mut(), &Waker::noop().clone()).is_pending());
            wait.as_mut().reset(start + Duration::from_millis(5));
            wait.as_mut().await;
            (later, start.elapsed())
        })
    });
    assert!(later >= Duration::from_millis(30) && later < LATE, "{later:?}");
    assert!(earlier >= Duration::from_millis(5) && earlier < LATE, "{earlier:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn the_waker_of_the_last_poll_is_the_one_woken() {
    let (first, second) = on_a_worker(|| {
        worker_runtime().block_on(async {
            let mut wait = pin!(sleep(Duration::from_millis(5)));
            let (first, one) = counted();
            let (second, two) = counted();
            assert!(poll_with(wait.as_mut(), &one).is_pending());
            assert!(poll_with(wait.as_mut(), &two).is_pending());
            sleep(Duration::from_millis(50)).await;
            (first.0.load(SeqCst), second.0.load(SeqCst))
        })
    });
    assert_eq!((first, second), (0, 1));
}

#[cfg(target_os = "linux")]
#[test]
fn a_worker_runtime_that_ends_wakes_its_waits_and_they_finish_on_tokios_timer() {
    let (woken, queued, ended) = on_a_worker(|| {
        let runtime = worker_runtime();
        let (count, waker) = counted();
        let mut wait = Box::pin(sleep(Duration::from_millis(20)));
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
            wait.as_mut().await;
            sleep(Duration::from_millis(1)).await;
        });
        (woken, queued, start.elapsed() < LATE)
    });
    assert_eq!((woken, queued, ended), (1, 0, true));
}
