use corten::prelude::*;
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

async fn private_failure() -> Result<&'static str, (corten::http::StatusCode, [(corten::http::header::HeaderName, &'static str); 1], &'static str)> {
    Err((
        corten::http::StatusCode::INTERNAL_SERVER_ERROR,
        [(corten::http::header::CACHE_CONTROL, "private")],
        "failed",
    ))
}

async fn inner_failure(Caller(_visitor): Caller<Visitor>) -> Result<&'static str, corten::Error> {
    Err(corten::Error::status(corten::http::StatusCode::INTERNAL_SERVER_ERROR))
}

async fn error_page(_: Failure, req: Req) -> HtmlResult {
    req.page(html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Error"</title>
                <Corten />
            </head>
            <body><main><p>"error"</p></main></body>
        </html>
    })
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
    let inner = App::new(inner::router()).router();
    App::new(outer::router()).error_page(error_page, ()).middleware(Relay(inner))
}
