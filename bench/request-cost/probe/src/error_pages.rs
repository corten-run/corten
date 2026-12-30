// error-pages: page routes whose handler fails, so the app draws its error page in the failure's
// place: a failure that says nothing of caching, one whose own `Cache-Control` names `private`,
// and one visitor's failure from another Corten app in this process, which a middleware relays as
// it came.
use std::sync::LazyLock;

use corten::{
    http::{header, Body, HeaderValue, IntoResponse, Request, Response, StatusCode},
    prelude::*,
};
use tower_service::Service;

#[corten::routes]
mod url {
    #[route("/failure", get = crate::error_pages::fails)]
    pub struct Silent;

    #[route("/private-failure", get = crate::error_pages::fails_privately)]
    pub struct Private;

    #[route("/relayed-failure", get = crate::error_pages::fails)]
    pub struct Relayed;
}

/// The other app. Its route goes without the error page, so its failure is still one when the app
/// in front of it gets it.
#[corten::routes]
mod other {
    #[route("/failure", get = crate::error_pages::fails, without(error_pages))]
    pub struct OneVisitors;
}

fn failure() -> corten::Error {
    corten::Error::status(StatusCode::INTERNAL_SERVER_ERROR)
}

async fn fails() -> corten::Result<&'static str> {
    Err(failure())
}

async fn fails_privately() -> Whole {
    Whole(([(header::CACHE_CONTROL, HeaderValue::from_static("private"))], failure()).into_response())
}

/// Reads who is asking, so the other app marks each of its answers as that visitor's.
struct ReadsTheVisitor;

impl Middleware for ReadsTheVisitor {
    async fn call(&self, req: Request, next: impl corten::Next) -> Response {
        let (parts, body) = req.into_parts();
        let _visitor = corten::Caller::<crate::Visitor>::find(&parts, &()).await;
        next.run(Request::from_parts(parts, body)).await
    }
}

/// Answers `/relayed-failure` with the other app's failure. The visitor is on the request to that
/// app alone, and a middleware's work is not taken for the route's, as a handler's would be: only
/// the mark on the answer says whose the failure is.
pub struct Relays;

impl Middleware for Relays {
    async fn call(&self, req: Request, next: impl corten::Next) -> Response {
        static OTHER: LazyLock<corten::Router> = LazyLock::new(|| App::new(other::router()).middleware(ReadsTheVisitor).router());
        if req.uri().path() != "/relayed-failure" {
            return next.run(req).await;
        }
        let asked = Request::builder().uri("/failure").header(header::COOKIE, "visitor=ann");
        match OTHER.clone().call(asked.body(Body::empty()).expect("a request")).await {
            Ok(answer) => answer,
            Err(never) => match never {},
        }
    }
}

/// An answer already made, with its headers and marks.
struct Whole(Response);

impl IntoResponse for Whole {
    fn into_response(self) -> Response {
        self.0
    }
}

impl corten::Answer for Whole {
    const FORMAT: corten::answer::Format = corten::answer::Format::Html;
    type Inputs = corten::answer::AnyInputs;
    type Rows = corten::answer::NotAFeed;
    type Kind = corten::AnyAnswer;
}

async fn error_page(_: Failure, req: Req) -> HtmlResult {
    let lang = req.lang().to_owned();
    req.page(html! {
        <!DOCTYPE html>
        <html lang={lang}>
            <head>
                <meta charset="utf-8">
                <title>"Error"</title>
                <Corten />
            </head>
            <body><main><p>"error"</p></main></body>
        </html>
    })
}

/// To be served behind [`Relays`].
pub fn app() -> App {
    App::new(url::router()).error_page(error_page, ())
}
