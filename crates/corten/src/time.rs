//! Waits that end at their deadline, not at the next millisecond after it (EXPERIMENT).
//!
//! On a [`crate::App::per_core`] worker (a current-thread runtime), [`sleep`] keeps its deadline in
//! a queue of the worker's own. Each answer the worker's connections write checks that queue, so on
//! a busy worker a wait ends within one answer of its deadline; a task of the worker's, set on
//! Tokio's timer for the earliest deadline, ends the waits on a worker with nothing to answer
//! (Tokio's timer rounds up to the next millisecond). Anywhere else it is `tokio::time::sleep`.
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

/// Waits `duration`. See the module.
pub fn sleep(duration: Duration) -> Sleep {
    sleep_until(Instant::now() + duration)
}

/// Waits until `deadline`. See the module.
pub fn sleep_until(deadline: Instant) -> Sleep {
    let on_worker = tokio::runtime::Handle::try_current()
        .is_ok_and(|handle| handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::CurrentThread);
    if on_worker {
        Sleep(Inner::Queued { deadline, slot: None })
    } else {
        Sleep(Inner::Tokio(Box::pin(tokio::time::sleep_until(deadline.into()))))
    }
}

/// A wait made by [`sleep`] or [`sleep_until`].
pub struct Sleep(Inner);

enum Inner {
    Queued { deadline: Instant, slot: Option<usize> },
    Tokio(Pin<Box<tokio::time::Sleep>>),
}

#[derive(Default)]
struct Queue {
    /// Deadlines and the slot of the wait each is for.
    heap: BinaryHeap<Reverse<(Instant, usize)>>,
    /// Each wait's waker, `None` once it fired or was dropped; a slot is reused once the heap no
    /// longer names it (it is popped).
    slots: Vec<Slot>,
    free: Vec<usize>,
    /// The backstop task's waker and the deadline its timer is set for.
    backstop: Option<(Waker, Option<Instant>)>,
    running: bool,
}

#[derive(Default)]
struct Slot {
    waker: Option<Waker>,
    fired: bool,
    queued: bool,
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match &mut self.get_mut().0 {
            Inner::Tokio(sleep) => sleep.as_mut().poll(cx),
            Inner::Queued { deadline, slot } => QUEUE.with(|queue| {
                let mut queue = queue.borrow_mut();
                match *slot {
                    Some(at) => {
                        if queue.slots[at].fired {
                            return Poll::Ready(());
                        }
                        let waker = &mut queue.slots[at].waker;
                        if !waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
                            *waker = Some(cx.waker().clone());
                        }
                        Poll::Pending
                    }
                    None => {
                        if *deadline <= Instant::now() {
                            return Poll::Ready(());
                        }
                        let at = match queue.free.pop() {
                            Some(at) => at,
                            None => {
                                queue.slots.push(Slot::default());
                                queue.slots.len() - 1
                            }
                        };
                        queue.slots[at] = Slot { waker: Some(cx.waker().clone()), fired: false, queued: true };
                        queue.heap.push(Reverse((*deadline, at)));
                        *slot = Some(at);
                        let earlier = queue.heap.peek().is_some_and(|Reverse((first, _))| first == deadline);
                        if !queue.running {
                            queue.running = true;
                            tokio::spawn(Backstop { timer: None });
                        } else if earlier {
                            if let Some((waker, set)) = &queue.backstop {
                                if set.is_none_or(|set| *deadline < set) {
                                    waker.wake_by_ref();
                                }
                            }
                        }
                        Poll::Pending
                    }
                }
            }),
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Inner::Queued { slot: Some(at), .. } = self.0 {
            let _ = QUEUE.try_with(|queue| {
                if let Ok(mut queue) = queue.try_borrow_mut() {
                    let slot = &mut queue.slots[at];
                    slot.waker = None;
                    if slot.queued {
                        // The heap still names it: popped later, freed then.
                        slot.fired = true;
                    } else {
                        queue.free.push(at);
                    }
                }
            });
        }
    }
}

impl Queue {
    /// Ends the waits whose deadline has come; the earliest left.
    fn fire(&mut self, now: Instant) -> Option<Instant> {
        while let Some(&Reverse((deadline, at))) = self.heap.peek() {
            if deadline > now {
                return Some(deadline);
            }
            self.heap.pop();
            let slot = &mut self.slots[at];
            slot.queued = false;
            match slot.waker.take() {
                Some(waker) => {
                    slot.fired = true;
                    waker.wake();
                }
                // Dropped before it fired.
                None => self.free.push(at),
            }
        }
        None
    }
}

/// Ends the waits whose deadline has come on this thread. Called as each answer is written.
#[inline]
pub(crate) fn pump() {
    QUEUE.with(|queue| {
        let mut queue = queue.borrow_mut();
        if !queue.heap.is_empty() {
            queue.fire(Instant::now());
        }
    });
}

/// The worker's task that ends waits when no answer is written to end them: on Tokio's timer,
/// set for the earliest deadline.
struct Backstop {
    timer: Option<Pin<Box<tokio::time::Sleep>>>,
}

impl Drop for Backstop {
    // A runtime that ends drops it: the next wait on this thread starts another.
    fn drop(&mut self) {
        let _ = QUEUE.try_with(|queue| {
            if let Ok(mut queue) = queue.try_borrow_mut() {
                queue.running = false;
                queue.backstop = None;
            }
        });
    }
}

impl Future for Backstop {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = self.get_mut();
        loop {
            let next = QUEUE.with(|queue| {
                let mut queue = queue.borrow_mut();
                let next = queue.fire(Instant::now());
                queue.backstop = Some((cx.waker().clone(), next));
                next
            });
            let Some(next) = next else {
                // Nothing waits: the next wait made on this thread wakes or remakes this task.
                return Poll::Pending;
            };
            let timer = this.timer.get_or_insert_with(|| Box::pin(tokio::time::sleep_until(next.into())));
            if timer.deadline() != next.into() {
                timer.as_mut().reset(next.into());
            }
            if timer.as_mut().poll(cx).is_pending() {
                return Poll::Pending;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_on_a_worker_ends_at_its_deadline_with_or_without_answers() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let start = Instant::now();
            sleep(Duration::from_millis(5)).await;
            assert!(start.elapsed() >= Duration::from_millis(5));
            // Many at once, some dropped early.
            let mut kept = Vec::new();
            for n in 0..50u64 {
                let wait = sleep(Duration::from_micros(500 + n * 37));
                if n % 3 == 0 {
                    drop(wait);
                } else {
                    kept.push(tokio::spawn(wait));
                }
            }
            for wait in kept {
                wait.await.unwrap();
            }
            assert!(start.elapsed() >= Duration::from_millis(5));
        });
    }

    #[test]
    fn pumping_ends_a_wait_whose_deadline_came() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let wait = tokio::spawn(sleep(Duration::from_micros(200)));
            tokio::task::yield_now().await;
            std::thread::sleep(Duration::from_micros(300));
            pump();
            wait.await.unwrap();
        });
    }

    #[test]
    fn off_a_worker_it_is_tokios() {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let wait = sleep(Duration::from_millis(1));
            assert!(matches!(wait.0, Inner::Tokio(_)));
            wait.await;
        });
    }
}
