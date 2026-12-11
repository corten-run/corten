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
        POOL.scope(Pool { owner, plan: self, slots: Default::default(), headers: Default::default() }, f)
    }
}
#[derive(Default)]
enum Spare {
    #[default]
    Fresh,
    Busy,
    Empty(RecycleBox<()>),
}
struct Pool {
    owner: u64,
    plan: Plan,
    slots: [Cell<Spare>; 2],
    headers: Cell<Option<http::HeaderMap>>,
}

pub(crate) fn release_parts(parts: http::request::Parts) {
    let _ = POOL.try_with(|pool| {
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
pub(crate) enum Answer {
    Boxed(Answering),
    Slot { value: Option<Erased>, owner: u64, index: usize },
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
                let empty = match pool.slots[index].replace(Spare::Busy) {
                    Spare::Empty(v) => v,
                    Spare::Fresh => RecycleBox::with_layout((), cap),
                    Spare::Busy => return None,
                };
                Some((empty, pool.owner))
            })
            .ok()
            .flatten();
        if let Some((empty, owner)) = slot {
            let stored: RecycleBox<dyn Future<Output = Response> + Send> = coerce_box!(RecycleBox::recycle(empty, value));
            Self::Slot { value: Some(RecycleBox::into_pin(stored)), owner, index }
        } else {
            Self::Boxed(Box::pin(value))
        }
    }
}
impl Drop for Answer {
    fn drop(&mut self) {
        if let Self::Slot { value, owner, index } = self {
            let empty = RecycleBox::vacate_pinned(value.take().unwrap());
            let _ = POOL.try_with(|pool| {
                if pool.owner == *owner {
                    pool.slots[*index].set(Spare::Empty(empty))
                }
            });
        }
    }
}
impl Future for Answer {
    type Output = Response;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Response> {
        match &mut *self {
            Self::Boxed(f) => f.as_mut().poll(cx),
            Self::Slot { value, .. } => value.as_mut().unwrap().as_mut().poll(cx),
        }
    }
}
