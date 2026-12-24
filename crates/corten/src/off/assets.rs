//! What shared code names of static files, in a build without pages: none is served.

use crate::response::Response;
use http::HeaderValue;

pub(crate) const IMMUTABLE: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");

#[derive(Clone)]
pub(crate) enum PendingMatch {}

#[allow(dead_code)]
pub(crate) fn finish_match(condition: &PendingMatch, _: &mut Response, _: bool) -> bool {
    match *condition {}
}

#[cfg(feature = "compress-rust")]
pub(crate) fn mark_identity_offer(_: &mut crate::http::Request) {}
