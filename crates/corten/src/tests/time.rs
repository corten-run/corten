//! `corten::time`: waits on a per-core worker end at their deadline, never before it.
use crate::time::{sleep, sleep_until, Sleep};
use std::time::{Duration, Instant};

const _: () = {
    const fn send_unpin<T: Send + Unpin>() {}
    send_unpin::<Sleep>();
};

#[test]
fn off_a_worker_a_wait_is_tokios_and_ends_after_its_deadline() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async {
        let start = Instant::now();
        let wait = sleep(Duration::from_millis(3));
        assert_eq!(wait.deadline(), wait.deadline());
        assert!(!wait.is_elapsed());
        wait.await;
        assert!(start.elapsed() >= Duration::from_millis(3));
        // A deadline already past is ready at once, and one too far for an `Instant` waits.
        sleep_until(start).await;
        let far = sleep(Duration::MAX);
        assert!(far.deadline() > Instant::now() + Duration::from_secs(86_400 * 365));
        #[cfg(target_os = "linux")]
        assert_eq!(crate::time::queued_here(), (0, 0), "nothing is queued off a worker");
    });
}

/// Runs `make()`'s future on a one-worker pool and returns its output.
#[cfg(target_os = "linux")]
fn on_a_worker<F: std::future::Future + Send + 'static>(make: impl FnOnce() -> F + Send + 'static) -> F::Output
where
    F::Output: Send + 'static,
{
    use crate::app::WorkerPool;
    let pool = WorkerPool::start(1, |_| WorkerPool::runtime()).unwrap();
    let (done, output) = std::sync::mpsc::channel();
    pool.handles[0].spawn(async move {
        let _ = done.send(make().await);
    });
    output.recv_timeout(Duration::from_secs(20)).expect("the worker finished")
}

#[cfg(target_os = "linux")]
#[test]
fn on_a_worker_waits_end_after_their_deadline_and_sooner_than_tokios() {
    let (ours, tokios, queued) = on_a_worker(|| async {
        let (mut ours, mut tokios) = (Vec::new(), Vec::new());
        for n in 0..40u64 {
            let wait = Duration::from_micros(1_300 + n * 97);
            let start = Instant::now();
            if n % 2 == 0 {
                sleep(wait).await;
                ours.push(start.elapsed().checked_sub(wait).expect("never before the deadline"));
            } else {
                tokio::time::sleep(wait).await;
                tokios.push(start.elapsed().saturating_sub(wait));
            }
        }
        (ours, tokios, crate::time::queued_here())
    });
    assert_eq!(queued, (20, 0), "each of ours was queued on the worker, and left it");
    let median = |mut late: Vec<Duration>| {
        late.sort();
        late[late.len() / 2]
    };
    let (ours, tokios) = (median(ours), median(tokios));
    // Tokio's: up to a millisecond to the next whole one, and up to another from where the idle
    // worker counts its wait. Ours: the timer's slack and the wake.
    assert!(ours < tokios, "median lateness: ours {ours:?}, Tokio's {tokios:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn many_waits_on_a_worker_end_after_their_deadlines_and_dropped_ones_leave_the_queue() {
    let (ended, queued) = on_a_worker(|| async {
        let mut tasks = Vec::new();
        for n in 0..300u64 {
            tasks.push(tokio::spawn(async move {
                let wait = Duration::from_micros(500 + (n * 7919) % 4_000);
                let start = Instant::now();
                if n % 3 == 0 {
                    // Dropped before its deadline.
                    let cut = tokio::time::timeout(Duration::from_micros(200), sleep(wait + Duration::from_millis(5))).await;
                    return cut.is_err();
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
    });
    assert_eq!(ended, 300, "every wait ended after its deadline, every cut one was cut");
    assert_eq!(queued, (300, 0), "all were queued, and none is left");
}

#[cfg(target_os = "linux")]
#[test]
fn a_wait_moved_off_its_worker_ends_on_tokios_timer() {
    let wait = on_a_worker(|| async {
        use std::future::Future;
        let mut wait = sleep(Duration::from_millis(4));
        // Queue it on the worker, then hand it over unfinished.
        let first = std::future::poll_fn(|cx| std::task::Poll::Ready(std::pin::Pin::new(&mut wait).poll(cx))).await;
        assert!(first.is_pending());
        assert_eq!(crate::time::queued_here().1, 1);
        Some(wait)
    })
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    let deadline = wait.deadline();
    runtime.block_on(wait);
    assert!(Instant::now() >= deadline);
}
