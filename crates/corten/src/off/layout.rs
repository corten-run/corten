//! What shared code names of layout reads, in a build without pages: nothing is ever started.

use crate::response::Response;
use std::any::TypeId;

#[derive(Clone)]
pub(crate) enum StartHere {}

impl StartHere {
    pub(crate) fn arrive(&self, _: &mut crate::http::Request, _: bool, _: bool) {
        match *self {}
    }
    pub(crate) fn extracted(&self, _: &mut http::request::Parts) {
        match *self {}
    }
    pub(crate) async fn fill(&self, _: Response) -> Response {
        match *self {}
    }
}

#[derive(Clone)]
pub(crate) enum Asking {}

impl Asking {
    pub(crate) fn mark(&self) {
        match *self {}
    }
}

#[derive(Clone)]
pub(crate) struct SameForAll;

#[derive(Clone)]
pub(crate) struct Gives(#[allow(dead_code)] pub(crate) &'static [fn() -> TypeId]);

#[derive(Clone)]
pub(crate) enum Pending {}

#[derive(Clone)]
pub(crate) struct NotAPageAnswer;

#[inline(always)]
pub(crate) fn reaches_late_route(_: &mut crate::http::Request) -> bool {
    false
}

pub(crate) fn at_late_route(_: &crate::http::Request) {}

pub(crate) async fn fill_after(_: (), answer: impl std::future::Future<Output = Response>) -> Response {
    answer.await
}
