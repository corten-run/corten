//! HTTP/1 already drains the written answer's headers into the next request. When a built-in
//! extractor releases that request, its cleared map can supply a typed answer on this connection.
use crate::{body::Body, handler::Request, response::APP_HEADERS};
use http::HeaderMap;
use std::{cell::Cell, future::Future};

tokio::task_local! { static EMPTY: Cell<Option<HeaderMap>>; }

pub(crate) fn scope<F: Future>(f: F) -> impl Future<Output = F::Output> {
    EMPTY.scope(Cell::new(None), f)
}

pub(crate) fn release(mut headers: HeaderMap) {
    if (APP_HEADERS..=32).contains(&headers.capacity()) && headers.len() <= 32 {
        let _ = EMPTY.try_with(|empty| {
            headers.clear();
            empty.set(Some(headers));
        });
    }
}

pub(crate) fn body(req: Request) -> Body {
    let (parts, body) = req.into_parts();
    release(parts.headers);
    body
}

pub(crate) fn take() -> HeaderMap {
    EMPTY.try_with(Cell::take).ok().flatten().unwrap_or_else(|| HeaderMap::with_capacity(APP_HEADERS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_empty_maps_cross_extraction_and_only_inside_their_connection() {
        scope(async {
            let mut map = HeaderMap::with_capacity(APP_HEADERS);
            map.append("x-test", "one".parse().unwrap());
            map.append("x-test", "two".parse().unwrap());
            release(map);
            scope(async { assert!(EMPTY.with(Cell::take).is_none()) }).await;
            let map = EMPTY.with(Cell::take).expect("outer connection can reuse its map");
            assert!(map.is_empty());
            assert!(map.get_all("x-test").iter().next().is_none());
            release(HeaderMap::with_capacity(64));
            assert!(EMPTY.with(Cell::take).is_none());
        })
        .await;
        assert!(take().is_empty());
    }
}
