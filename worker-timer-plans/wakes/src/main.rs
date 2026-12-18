//! `wakes <tokio|timerfd|thread> <tasks> <delay µs> <seconds>`: on one current-thread runtime,
//! <tasks> tasks each wait <delay> again and again for <seconds>. Prints how late the waits ended
//! (median, p90, p99, mean, in µs), and, per wait, the process's CPU time (µs) and the context
//! switches of every thread and of the runtime's thread.
//!
//! - tokio: tokio::time::sleep_until.
//! - timerfd: one timerfd the runtime's I/O driver reads, set for the earliest deadline in a
//!   thread-local heap; a task on the runtime ends the due waits when it is readable (the
//!   mechanism of corten::time's worker queue, without its park hooks, grain or step).
//! - threadslack: thread, with the timer thread's timer slack set to 1 ns (prctl).
//! - thread: one timer thread, holding the deadlines in a heap behind a mutex, sleeps with
//!   park_timeout until the earliest and wakes each due wait's task through its Waker, from its
//!   own thread; a wait that becomes the earliest unparks it.
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::future::Future;
use std::os::fd::OwnedFd;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

struct Due {
    at: Instant,
    seq: u64,
    waker: Waker,
}

impl PartialEq for Due {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.seq) == (other.at, other.seq)
    }
}
impl Eq for Due {}
impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Due {
    // Soonest first in a max-heap.
    fn cmp(&self, other: &Self) -> Ordering {
        (other.at, other.seq).cmp(&(self.at, self.seq))
    }
}

// ---- timerfd ----

struct Local {
    heap: BinaryHeap<Due>,
    seq: u64,
    armed: Option<Instant>,
    fd: Option<Arc<tokio::io::unix::AsyncFd<OwnedFd>>>,
}

thread_local! {
    static LOCAL: RefCell<Local> = const { RefCell::new(Local { heap: BinaryHeap::new(), seq: 0, armed: None, fd: None }) };
    static WAITS: Cell<u64> = const { Cell::new(0) };
}

fn set_fd(fd: &OwnedFd, after: Option<Duration>) {
    use rustix::time::{timerfd_settime, Itimerspec, TimerfdTimerFlags, Timespec};
    let after = after.map_or(Duration::ZERO, |a| a.max(Duration::from_nanos(1)));
    let value = Itimerspec {
        it_interval: Timespec { tv_sec: 0, tv_nsec: 0 },
        it_value: Timespec { tv_sec: after.as_secs() as i64, tv_nsec: after.subsec_nanos() as _ },
    };
    timerfd_settime(fd, TimerfdTimerFlags::empty(), &value).expect("timerfd_settime");
}

fn arm(local: &mut Local, now: Instant) {
    let next = local.heap.peek().map(|due| due.at);
    if next != local.armed {
        set_fd(local.fd.as_ref().unwrap().get_ref(), next.map(|at| at.saturating_duration_since(now)));
        local.armed = next;
    }
}

struct FdSleep {
    at: Instant,
    queued: bool,
}

impl Future for FdSleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let now = Instant::now();
        if now >= self.at {
            return Poll::Ready(());
        }
        if !self.queued {
            self.queued = true;
            let at = self.at;
            LOCAL.with(|local| {
                let mut local = local.borrow_mut();
                local.seq += 1;
                let seq = local.seq;
                local.heap.push(Due { at, seq, waker: cx.waker().clone() });
                if local.armed.is_none_or(|armed| at < armed) {
                    arm(&mut local, now);
                }
            });
        }
        Poll::Pending
    }
}

async fn fd_driver(fd: Arc<tokio::io::unix::AsyncFd<OwnedFd>>) {
    loop {
        let mut ready = fd.readable().await.expect("readable");
        ready.clear_ready();
        let mut wakers = Vec::new();
        LOCAL.with(|local| {
            let mut local = local.borrow_mut();
            let now = Instant::now();
            if local.armed.is_some_and(|armed| armed <= now) {
                local.armed = None;
            }
            while local.heap.peek().is_some_and(|due| due.at <= now) {
                wakers.push(local.heap.pop().unwrap().waker);
            }
            arm(&mut local, now);
        });
        wakers.into_iter().for_each(Waker::wake);
    }
}

// ---- thread ----

struct Shared {
    heap: Mutex<(BinaryHeap<Due>, u64)>,
    thread: OnceLock<std::thread::Thread>,
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

fn timer_thread(shared: Arc<Shared>) {
    loop {
        let mut wakers = Vec::new();
        let next = {
            let mut heap = shared.heap.lock().unwrap();
            let now = Instant::now();
            while heap.0.peek().is_some_and(|due| due.at <= now) {
                wakers.push(heap.0.pop().unwrap().waker);
            }
            heap.0.peek().map(|due| due.at)
        };
        wakers.into_iter().for_each(Waker::wake);
        match next {
            Some(at) => std::thread::park_timeout(at.saturating_duration_since(Instant::now())),
            None => std::thread::park(),
        }
    }
}

struct ThreadSleep {
    at: Instant,
    queued: bool,
}

impl Future for ThreadSleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if Instant::now() >= self.at {
            return Poll::Ready(());
        }
        if !self.queued {
            self.queued = true;
            let shared = SHARED.get().unwrap();
            let earliest = {
                let mut heap = shared.heap.lock().unwrap();
                heap.1 += 1;
                let seq = heap.1;
                let earliest = heap.0.peek().is_none_or(|due| self.at < due.at);
                heap.0.push(Due { at: self.at, seq, waker: cx.waker().clone() });
                earliest
            };
            if earliest {
                shared.thread.get().unwrap().unpark();
            }
        }
        Poll::Pending
    }
}

// ---- measuring ----

/// CPU time of every thread of the process so far, in nanoseconds (schedstat).
fn cpu_ns() -> u64 {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .map(|t| {
            let s = std::fs::read_to_string(format!("{}/schedstat", t.unwrap().path().display())).unwrap_or_default();
            s.split_whitespace().next().map_or(0, |n| n.parse::<u64>().unwrap())
        })
        .sum()
}

fn switches(path: &str) -> u64 {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("voluntary_ctxt_switches") || l.starts_with("nonvoluntary_ctxt_switches"))
        .map(|l| l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap())
        .sum()
}

fn all_switches() -> u64 {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .map(|t| switches(&format!("{}/status", t.unwrap().path().display())))
        .sum()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: wakes <tokio|timerfd|thread> <tasks> <delay µs> <seconds>";
    let mode = args.get(1).expect(usage).clone();
    let tasks: u64 = args.get(2).expect(usage).parse().unwrap();
    let delay = Duration::from_micros(args.get(3).expect(usage).parse().unwrap());
    let seconds: u64 = args.get(4).expect(usage).parse().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    if mode == "thread" || mode == "threadslack" {
        let slack = mode == "threadslack";
        let shared = Arc::new(Shared { heap: Mutex::new((BinaryHeap::new(), 0)), thread: OnceLock::new() });
        let for_thread = shared.clone();
        let handle = std::thread::Builder::new().name("timer".into()).spawn(move || {
                if slack {
                    rustix::thread::set_current_timer_slack(std::num::NonZeroU64::new(1)).expect("PR_SET_TIMERSLACK");
                }
                timer_thread(for_thread)
            })
            .unwrap();
        shared.thread.set(handle.thread().clone()).unwrap();
        SHARED.set(shared).ok();
    }
    let late = runtime.block_on(async {
        if mode == "timerfd" {
            use rustix::time::{timerfd_create, TimerfdClockId, TimerfdFlags};
            let fd = timerfd_create(TimerfdClockId::Monotonic, TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC).unwrap();
            let fd = Arc::new(tokio::io::unix::AsyncFd::with_interest(fd, tokio::io::Interest::READABLE).unwrap());
            LOCAL.with(|local| local.borrow_mut().fd = Some(fd.clone()));
            tokio::spawn(fd_driver(fd));
        }
        // Warm up, then measure.
        tokio::time::sleep(Duration::from_millis(200)).await;
        let (cpu0, sw0, own0, t0) = (cpu_ns(), all_switches(), switches("/proc/thread-self/status"), Instant::now());
        let end = t0 + Duration::from_secs(seconds);
        let mut handles = Vec::new();
        for n in 0..tasks {
            let mode = mode.clone();
            handles.push(tokio::spawn(async move {
                // Spread the first deadlines across one delay.
                tokio::time::sleep(delay * n as u32 / tasks.max(1) as u32).await;
                let mut late = Vec::new();
                while Instant::now() < end {
                    let at = Instant::now() + delay;
                    match mode.as_str() {
                        "tokio" => tokio::time::sleep_until(at.into()).await,
                        "timerfd" => FdSleep { at, queued: false }.await,
                        "thread" | "threadslack" => ThreadSleep { at, queued: false }.await,
                        _ => panic!("mode"),
                    }
                    late.push(Instant::now().saturating_duration_since(at).as_nanos() as u64);
                    WAITS.set(WAITS.get() + 1);
                }
                late
            }));
        }
        let mut late = Vec::new();
        for handle in handles {
            late.extend(handle.await.unwrap());
        }
        let (cpu1, sw1, own1, t1) = (cpu_ns(), all_switches(), switches("/proc/thread-self/status"), Instant::now());
        (late, cpu1 - cpu0, sw1 - sw0, own1 - own0, t1 - t0)
    });
    let (mut late, cpu, sw, own, took) = late;
    late.sort_unstable();
    let n = late.len() as f64;
    let q = |p: f64| late[((late.len() - 1) as f64 * p).round() as usize] as f64 / 1000.0;
    let mean = late.iter().sum::<u64>() as f64 / n / 1000.0;
    let cpu_us = cpu as f64 / 1000.0;
    println!(
        "mode={mode} tasks={tasks} delay_us={} seconds={:.2} waits={} late_us p50={:.1} p90={:.1} p99={:.1} mean={:.1} cpu_us_per_wait={:.2} switches_per_wait={:.3} runtime_thread_switches_per_wait={:.3}",
        delay.as_micros(),
        took.as_secs_f64(),
        late.len(),
        q(0.5),
        q(0.9),
        q(0.99),
        mean,
        cpu_us / n,
        sw as f64 / n,
        own as f64 / n
    );
}
