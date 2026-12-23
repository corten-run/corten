use corten::prelude::*;
use corten::http::IntoResponse;
use tower::ServiceExt;

#[corten::routes]
mod outer {
    #[route("/failure", get = crate::error_pages::failure)]
    pub struct Failure;

    #[route("/private-failure", get = crate::error_pages::private_failure)]
    pub struct PrivateFailure;

    #[route("/relayed-failure", get = crate::error_pages::relayed_failure)]
    pub struct RelayedFailure;
}

#[corten::routes]
mod inner {
    #[route("/failure", get = crate::error_pages::inner_failure, without(error_pages))]
    pub struct Failure;
}

#[derive(Clone, Hash)]
struct Visitor;

impl<S: Sync> corten::Identify<S> for Visitor {
    async fn identify(parts: &corten::http::request::Parts, _: &S) -> std::result::Result<Self, corten::Refused> {
        if parts.headers.contains_key("x-probe-visitor") {
            Ok(Self)
        } else {
            Err(corten::Refused::forbidden())
        }
    }
}

async fn failure() -> Result<&'static str, corten::Error> {
    Err(corten::Error::status(corten::http::StatusCode::INTERNAL_SERVER_ERROR))
}

async fn private_failure() -> PrivateFailure {
    PrivateFailure((
        corten::http::StatusCode::INTERNAL_SERVER_ERROR,
        [(corten::http::header::CACHE_CONTROL, "private")],
        "failed",
    ).into_response())
}

async fn inner_failure() -> Result<&'static str, corten::Error> {
    Err(corten::Error::status(corten::http::StatusCode::INTERNAL_SERVER_ERROR))
}

async fn relayed_failure() -> &'static str {
    "unused"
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

struct MarkVisitor;

impl Middleware for MarkVisitor {
    async fn call(&self, req: corten::http::Request, next: impl Next) -> corten::http::Response {
        let (parts, body) = req.into_parts();
        let _ = Caller::<Visitor>::find(&parts, &()).await;
        next.run(corten::http::Request::from_parts(parts, body)).await
    }
}

struct PrivateFailure(corten::http::Response);

impl corten::http::IntoResponse for PrivateFailure {
    fn into_response(self) -> corten::http::Response {
        self.0
    }
}

impl corten::Answer for PrivateFailure {
    const FORMAT: corten::answer::Format = corten::answer::Format::Html;
    const KEEPS_STAGES: bool = false;
    type Inputs = corten::answer::AnyInputs;
    type Rows = corten::answer::NotAFeed;
    type Kind = corten::AnyAnswer;
}

#[derive(Clone)]
struct Relay(corten::Router);

impl Middleware for Relay {
    async fn call(&self, req: corten::http::Request, next: impl Next) -> corten::http::Response {
        if req.uri().path() != "/relayed-failure" {
            return next.run(req).await;
        }
        let (mut parts, body) = req.into_parts();
        parts.uri = "/failure".parse().unwrap();
        parts.headers.insert("x-probe-visitor", corten::http::HeaderValue::from_static("one"));
        self.0.clone().oneshot(corten::http::Request::from_parts(parts, body)).await.unwrap()
    }
}

pub fn app() -> App {
    let inner = App::new(inner::router()).middleware(MarkVisitor).router();
    App::new(outer::router()).error_page(error_page, ()).middleware(Relay(inner))
}
