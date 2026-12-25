//! What a typed answer's mark ([`Typed`]) says to the app's own keeping of it.
use std::time::Duration;

use crate::body::Body;
use crate::cache::{Cache, Typed};
use crate::response::Response;

/// The lifetime, the two windows past it and how long it may be given at all, in seconds, or
/// `None` for an answer the app does not keep.
fn mark(cache: Cache) -> Option<(u64, u64, u64, u64)> {
    let mut res = Response::new(Body::empty());
    cache.apply(&mut res);
    Typed::shared(&res).map(|(typed, lifetime)| (lifetime, typed.stale(), typed.if_error(), typed.lasts()))
}

/// The windows past a lifetime overlap (RFC 5861), so an answer lasts for the longer one, and
/// `s-maxage` ends both: a shared cache may not give such an answer stale (RFC 9111 4.2.4).
#[test]
fn a_mark_has_the_lifetime_and_the_windows_of_a_shared_cache() {
    let seconds = Duration::from_secs;
    let public = Cache::public(seconds(60)).stale_while_revalidate(seconds(30)).stale_if_error(seconds(600));
    assert_eq!(mark(public), Some((60, 30, 600, 660)));
    assert_eq!(mark(public.shared(seconds(10))), Some((10, 0, 0, 10)));
    assert_eq!(mark(public.shared(Duration::ZERO)), None, "a shared cache keeps nothing");
    assert_eq!(mark(Cache::no_store()), None);
    assert_eq!(mark(Cache::immutable()), None, "its URL names it");
}

/// The mark holds 32 bits: a longer time is the most it holds, not what is left of it past that.
#[test]
fn a_time_too_long_for_a_mark_is_the_longest_it_holds() {
    let long = Duration::from_secs(u64::from(u32::MAX) + 1);
    let most = u64::from(u32::MAX);
    let public = Cache::public(long).stale_while_revalidate(long).stale_if_error(long);
    assert_eq!(mark(public), Some((most, most, most, 2 * most)));
}
