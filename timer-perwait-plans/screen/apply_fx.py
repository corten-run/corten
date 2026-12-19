#!/usr/bin/env python3
"""The timer-diag lane's FX patch, carried onto this lane's queue: apply_fx.py <checkout>.

FX: a busy worker's I/O driver ends the due waits in place (a waker of the queue's own on the
timer's readiness), and while waits are due within 1 ms it writes an eventfd for the next read of
I/O to look again instead of setting the timer. On this lane's queue, a wait queued while that
eventfd is written reads no clock either: the next read of I/O looks.
"""
import sys

root = sys.argv[1]


def edit(path, pairs):
    full = f"{root}/{path}"
    text = open(full).read()
    for old, new in pairs:
        if text.count(old) != 1:
            raise SystemExit(f"{path}: {text.count(old)} of {old[:70]!r}")
        text = text.replace(old, new)
    open(full, "w").write(text)


edit(
    "crates/corten/Cargo.toml",
    [
        (
            'rustix = { version = "1", default-features = false, features = ["std", "time"] }',
            'rustix = { version = "1", default-features = false, features = ["std", "time", "event"] }',
        )
    ],
)

edit(
    "crates/corten/src/time.rs",
    [
        (
            "/// About thirty years: as Tokio does,",
            """/// How far off a busy worker's next wait may be for its I/O driver to look at the queue at its next
/// read of I/O instead of setting the timer: about as long as 61 tasks take. A wait further off
/// gets the timer, so a busy worker whose waits are all far off writes nothing at each read.
#[cfg(target_os = "linux")]
const SOON: Duration = Duration::from_millis(1);

/// About thirty years: as Tokio does,""",
        ),
        (
            "    use super::{BUSY, GRAIN, STEP};\n",
            "    use super::{BUSY, GRAIN, SOON, STEP};\n    use rustix::event::{eventfd, EventfdFlags};\n",
        ),
        (
            "    const GRAIN_NS: u64 = GRAIN.as_nanos() as u64;\n",
            "    const GRAIN_NS: u64 = GRAIN.as_nanos() as u64;\n    const SOON_NS: u64 = SOON.as_nanos() as u64;\n",
        ),
        (
            """        /// Set while `AWAY` holds one of this queue's waits (`Running::away`).
        away: Arc<AtomicBool>,
    }

    fn insert(""",
            """        /// Set while `AWAY` holds one of this queue's waits (`Running::away`).
        away: Arc<AtomicBool>,
        /// What a busy worker's I/O driver reads at every turn: an `eventfd` written each time
        /// the driver has looked at the queue and waits are left, so the next turn looks again.
        turn: Arc<AsyncFd<OwnedFd>>,
        /// Between the worker's park and unpark hooks.
        parked: bool,
        /// `turn` is written and the driver has not read it: the queue is looked at when the
        /// worker next reads its I/O, so no wait sets the timer. Parking sets it regardless.
        turning: bool,
    }

    fn insert(""",
        ),
        (
            """                let Some(queue) = slot.as_mut() else { return };
                if parking && queue.away.load(Relaxed) {""",
            """                let Some(queue) = slot.as_mut() else { return };
                queue.parked = parking;
                if parking && queue.away.load(Relaxed) {""",
        ),
        (
            """            let id = QUEUES.fetch_add(1, Relaxed);
            let away = Arc::new(AtomicBool::new(false));
            self::away().running.push(Running { id, backstop: None, away: away.clone() });
            tokio::spawn(Backstop { id, timer: timer.clone(), waker: None });""",
            """            #[allow(deprecated)]
            let turn = Arc::new(AsyncFd::with_interest(
                eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)?,
                tokio::io::Interest::READABLE,
            )?);
            let id = QUEUES.fetch_add(1, Relaxed);
            let away = Arc::new(AtomicBool::new(false));
            self::away().running.push(Running { id, backstop: None, away: away.clone() });
            tokio::spawn(Backstop { id, timer: timer.clone(), turn: turn.clone(), waker: None, ring: None, turn_ring: None });""",
        ),
        (
            """                failed: false,
                away,
            })""",
            """                failed: false,
                away,
                turn,
                parked: false,
                turning: false,
            })""",
        ),
        (
            "            let sooner = self.armed.is_none_or(|armed| step < armed);\n",
            "            // While `turn` is written the next read of I/O looks: no timer to set sooner.\n"
            "            let sooner = !self.turning && self.armed.is_none_or(|armed| step < armed);\n",
        ),
        (
            "            if self.armed.is_none_or(|armed| step < armed) {\n                let now = self.now();\n                self.arm_sooner(step, now);",
            "            if !self.turning && self.armed.is_none_or(|armed| step < armed) {\n                let now = self.now();\n                self.arm_sooner(step, now);",
        ),
        (
            """        fn arm_sooner(&mut self, step: u64, now: u64) {
""",
            """        fn arm_sooner(&mut self, step: u64, now: u64) {
            if self.turning {
                // The worker looks at its next read of I/O, sooner than any timer it could set
                // would have it look, and sets the timer when it parks.
                return;
            }
""",
        ),
        (
            """        /// Takes the wakers of the waits due by `now`, soonest step first. A timer that has gone
""",
            """        /// Once the worker's I/O driver has ended the due waits: how the queue is next looked at.
        /// A worker that is not parked read its I/O between runs of tasks, and will again within
        /// 61 tasks: when its next wait is due within `SOON`, `turn` is written, so that read
        /// looks at the queue, and the timer is left alone. A parked worker, one whose next wait
        /// is further off, or one whose `turn` could not be written, sets the timer for the next
        /// wait, as its park hook does.
        fn look_again(&mut self, now: u64) {
            let Some(next) = self.next() else { return };
            if !self.parked && !self.turning && next.saturating_mul(STEP_NS) <= now.saturating_add(SOON_NS) {
                self.turning = rustix::io::write(self.turn.get_ref(), &1u64.to_ne_bytes()).is_ok();
            }
            // While `turn` is written the next read looks, and comes back here.
            self.arm_sooner(next, now);
        }

        /// Takes the wakers of the waits due by `now`, soonest step first. A timer that has gone
""",
        ),
        (
            """        timer: Arc<AsyncFd<OwnedFd>>,
        /// The waker last left in `AWAY` for this task.
        waker: Option<Waker>,
    }
""",
            """        timer: Arc<AsyncFd<OwnedFd>>,
        /// The queue's `turn`.
        turn: Arc<AsyncFd<OwnedFd>>,
        /// The waker last left in `AWAY` for this task.
        waker: Option<Waker>,
        /// The waker the timer's readiness wakes: it ends the due waits in place, from the
        /// worker's I/O driver, and wakes this task only when it cannot.
        ring: Option<Waker>,
        /// The same for `turn`'s readiness.
        turn_ring: Option<Waker>,
    }

    /// What the worker's I/O driver wakes when the timer goes off, or reads `turn`. A busy worker
    /// reads its I/O between runs of tasks, without its park hooks; waking a task there would put
    /// the due waits behind every task already queued, and their own tasks behind those again.
    /// Ending them as the driver reads its I/O puts their tasks in the queue where Tokio's own
    /// timer would.
    struct Ring {
        id: u64,
        backstop: Waker,
        /// For `turn`, not the timer.
        turn: bool,
    }

    impl std::task::Wake for Ring {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            if !ring_here(self) {
                self.backstop.wake_by_ref();
            }
        }
    }

    /// Ends this thread's due waits for the timer that went off, and waits for it again; `false`
    /// when this is not the queue's thread, or its queue is in use, or its timer failed, for the
    /// backstop task to see to.
    fn ring_here(ring: &Arc<Ring>) -> bool {
        let mut wakers = Vec::new();
        let done = QUEUE
            .try_with(|slot| {
                let Ok(mut slot) = slot.try_borrow_mut() else { return false };
                let Some(queue) = slot.as_mut().filter(|queue| queue.id == ring.id) else { return false };
                let waker = Waker::from(ring.clone());
                let mut cx = Context::from_waker(&waker);
                let source = if ring.turn { &queue.turn } else { &queue.timer };
                loop {
                    match source.poll_read_ready(&mut cx) {
                        // `turn` is not read either: each write to it is read by the driver once.
                        Poll::Ready(Ok(mut ready)) => ready.clear_ready(),
                        Poll::Ready(Err(_)) => return false,
                        Poll::Pending => break,
                    }
                }
                if ring.turn {
                    queue.turning = false;
                }
                if queue.away.load(Relaxed) {
                    queue.let_go_of_away(&mut wakers);
                }
                let now = queue.now();
                queue.fire(now, &mut wakers);
                queue.look_again(now);
                if queue.failed {
                    end(&mut slot, &mut wakers);
                }
                true
            })
            .unwrap_or(false);
        wakers.into_iter().for_each(Waker::wake);
        done
    }
""",
        ),
        (
            """                running.backstop = Some(cx.waker().clone());
                this.waker = Some(cx.waker().clone());
            }
            loop {
                match this.timer.poll_read_ready(cx) {""",
            """                running.backstop = Some(cx.waker().clone());
                this.waker = Some(cx.waker().clone());
                this.ring = Some(Waker::from(Arc::new(Ring { id: this.id, backstop: cx.waker().clone(), turn: false })));
                this.turn_ring = Some(Waker::from(Arc::new(Ring { id: this.id, backstop: cx.waker().clone(), turn: true })));
            }
            // `turn` read here, not by its waker (the queue was in use, or this is another
            // thread): the timer is set below instead, for the queue to be looked at.
            let mut turned = false;
            let turn_ring = this.turn_ring.clone().unwrap_or_else(|| cx.waker().clone());
            let mut turn_ring = Context::from_waker(&turn_ring);
            while let Poll::Ready(ready) = this.turn.poll_read_ready(&mut turn_ring) {
                match ready {
                    Ok(mut ready) => ready.clear_ready(),
                    // The timer's failure, read next, ends the queue.
                    Err(_) => break,
                }
                turned = true;
            }
            let ring = this.ring.clone().unwrap_or_else(|| cx.waker().clone());
            let mut ring = Context::from_waker(&ring);
            loop {
                match this.timer.poll_read_ready(&mut ring) {""",
        ),
        (
            """                    queue.fire(now, &mut wakers);
                    if !wakers.is_empty() || queue.armed.is_none() {
                        // The timer went off and no park hook ended its waits""",
            """                    queue.fire(now, &mut wakers);
                    if turned {
                        queue.turning = false;
                    }
                    if !queue.turning && (!wakers.is_empty() || queue.armed.is_none() || turned) {
                        // The timer went off and no park hook ended its waits""",
        ),
    ],
)
print("fx applied")
