//! Connection-owned storage for the stages and the typed endpoint. Outside its owner's poll a
//! future remains independently owned; if dropped there its allocation is simply freed.
use crate::{response::Response, router::Answering};
use recycle_box::{coerce_box, RecycleBox};
use std::{
    alloc::Layout,
    cell::Cell,
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicU64, Ordering},
    task::{Context, Poll},
};

pub(crate) fn layout<A, F>(_: impl FnOnce(A) -> F) -> Layout {
    Layout::new::<F>()
}

#[derive(Clone, Copy)]
pub(crate) struct Plan(pub(crate) [Layout; 2]);
impl Default for Plan {
    fn default() -> Self {
        Self([Layout::new::<()>(); 2])
    }
}
impl Plan {
    pub(crate) fn include(&mut self, i: usize, v: Layout) {
        let old = self.0[i];
        self.0[i] = Layout::from_size_align(old.size().max(v.size()), old.align().max(v.align())).unwrap();
    }
    pub(crate) fn scope<F: Future>(self, f: F) -> impl Future<Output = F::Output> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let owner = NEXT.fetch_add(1, Ordering::Relaxed);
        POOL.scope(
            Pool { owner, plan: self, slots: Default::default(), headers: Default::default(), extensions: Default::default() },
            f,
        )
    }
}
#[derive(Default)]
enum Spare {
    #[default]
    Fresh,
    Busy,
    Empty(RecycleBox<()>, Box<Ticket>),
}
struct Pool {
    owner: u64,
    plan: Plan,
    slots: [Cell<Spare>; 2],
    headers: Cell<Option<http::HeaderMap>>,
    extensions: Cell<http::Extensions>,
}

pub(crate) fn extensions() -> http::Extensions {
    POOL.try_with(|pool| pool.extensions.take()).unwrap_or_default()
}

pub(crate) fn release_parts(parts: http::request::Parts) {
    let _ = POOL.try_with(|pool| {
        let mut extensions = parts.extensions;
        if !extensions.is_empty() && extensions.len() <= 8 {
            extensions.clear();
            pool.extensions.set(extensions);
        }
        let mut headers = parts.headers;
        if (crate::response::APP_HEADERS..=32).contains(&headers.capacity()) && headers.len() <= 32 {
            headers.clear();
            pool.headers.set(Some(headers));
        }
    });
}

pub(crate) fn body(req: crate::handler::Request) -> crate::body::Body {
    let (parts, body) = req.into_parts();
    release_parts(parts);
    body
}

pub(crate) fn headers() -> http::HeaderMap {
    POOL.try_with(|pool| pool.headers.take())
        .ok()
        .flatten()
        .unwrap_or_else(|| http::HeaderMap::with_capacity(crate::response::APP_HEADERS))
}
tokio::task_local! {static POOL: Pool;}
type Erased = Pin<RecycleBox<dyn Future<Output = Response> + Send>>;
pub(crate) struct Ticket {
    value: Option<Erased>,
    owner: u64,
    index: usize,
}
pub(crate) enum Answer {
    Boxed(Answering),
    Slot(Option<Box<Ticket>>),
}
impl Answer {
    pub(crate) fn new<F: Future<Output = Response> + Send + 'static>(index: usize, value: F) -> Self {
        let slot = POOL
            .try_with(|pool| {
                let cap = pool.plan.0[index];
                let need = Layout::new::<F>();
                if cap.size() < need.size() || cap.align() < need.align() {
                    return None;
                }
                match pool.slots[index].replace(Spare::Busy) {
                    Spare::Empty(v, ticket) => Some((v, ticket)),
                    Spare::Fresh => {
                        Some((RecycleBox::with_layout((), cap), Box::new(Ticket { value: None, owner: pool.owner, index })))
                    }
                    Spare::Busy => None,
                }
            })
            .ok()
            .flatten();
        if let Some((empty, mut ticket)) = slot {
            let stored: RecycleBox<dyn Future<Output = Response> + Send> = coerce_box!(RecycleBox::recycle(empty, value));
            ticket.value = Some(RecycleBox::into_pin(stored));
            Self::Slot(Some(ticket))
        } else {
            Self::Boxed(Box::pin(value))
        }
    }
}
impl Drop for Answer {
    fn drop(&mut self) {
        if let Self::Slot(ticket) = self {
            let mut ticket = ticket.take().unwrap();
            let empty = RecycleBox::vacate_pinned(ticket.value.take().unwrap());
            let _ = POOL.try_with(|pool| {
                if pool.owner == ticket.owner {
                    pool.slots[ticket.index].set(Spare::Empty(empty, ticket))
                }
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicUsize, Arc};
    struct Count(Arc<AtomicUsize>);
    impl Drop for Count {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[tokio::test]
    async fn slot_cancel_overlap_and_too_large() {
        let drops = Arc::new(AtomicUsize::new(0));
        let make = || {
            let guard = Count(drops.clone());
            async move {
                std::future::pending::<()>().await;
                drop(guard);
                Response::default()
            }
        };
        let mut plan = Plan::default();
        plan.include(0, layout(|()| make()));
        plan.scope(async {
            let first = Answer::new(0, make());
            assert!(matches!(first, Answer::Slot(_)));
            let overlap = Answer::new(0, make());
            assert!(matches!(overlap, Answer::Boxed(_)));
            drop(overlap);
            drop(first);
            assert_eq!(drops.load(Ordering::Relaxed), 2);
            let reused = Answer::new(0, make());
            assert!(matches!(reused, Answer::Slot(_)));
            drop(reused);
            let large = [0u8; 4096];
            let large = Answer::new(0, async move {
                std::hint::black_box(large);
                Response::default()
            });
            assert!(matches!(large, Answer::Boxed(_)));
        })
        .await;
        assert_eq!(drops.load(Ordering::Relaxed), 3);
    }

    #[tokio::test]
    async fn reclaimed_maps_have_no_values() {
        Plan::default()
            .scope(async {
                let (mut parts, ()) = http::Request::new(()).into_parts();
                parts.headers = http::HeaderMap::with_capacity(crate::response::APP_HEADERS);
                parts.headers.append("cookie", "one".parse().unwrap());
                parts.headers.append("cookie", "two".parse().unwrap());
                parts.extensions.insert(99u32);
                release_parts(parts);
                assert!(headers().is_empty());
                assert!(extensions().get::<u32>().is_none());
            })
            .await;
    }
}

impl Future for Answer {
    type Output = Response;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Response> {
        match &mut *self {
            Self::Boxed(f) => f.as_mut().poll(cx),
            Self::Slot(ticket) => ticket.as_mut().unwrap().value.as_mut().unwrap().as_mut().poll(cx),
        }
    }
}
