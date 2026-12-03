use corten::http::{header, Body, HeaderValue, IntoResponse, Method, Request, Response, StatusCode};
use corten::{App, Middleware, Next, Router};
use tower::ServiceExt as _;

#[corten::routes]
mod url {
    #[route("/", get = crate::home)]
    pub struct Home;
}

async fn home() -> &'static str {
    "home"
}

#[derive(Clone)]
struct EarlyAnswer(StatusCode, Option<HeaderValue>);

impl Middleware for EarlyAnswer {
    async fn call(&self, _: Request, _: impl Next) -> Response {
        let mut response = self.0.into_response();
        if let Some(allow) = &self.1 {
            response.headers_mut().insert(header::ALLOW, allow.clone());
        }
        response
    }
}

#[derive(Clone)]
struct RemoveAllow;

impl Middleware for RemoveAllow {
    async fn call(&self, request: Request, next: impl Next) -> Response {
        let mut response = next.run(request).await;
        assert_eq!(response.headers_mut().remove(header::ALLOW).unwrap(), "GET,HEAD");
        response
    }
}

async fn options(router: Router) -> Response {
    router.oneshot(Request::builder().method(Method::OPTIONS).uri("/").body(Body::empty()).unwrap()).await.unwrap()
}

#[tokio::test]
async fn allow_belongs_to_the_endpoint_that_answered() {
    let app = || App::new(url::router());
    let router_answer = options(app().router()).await;
    assert_eq!(router_answer.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(router_answer.headers()[header::ALLOW], "GET,HEAD");

    for status in [StatusCode::MISDIRECTED_REQUEST, StatusCode::METHOD_NOT_ALLOWED] {
        let answer = options(app().middleware(EarlyAnswer(status, None)).router()).await;
        assert_eq!(answer.status(), status);
        assert!(!answer.headers().contains_key(header::ALLOW), "early {status} borrowed the route's Allow");
    }

    let own = HeaderValue::from_static("OPTIONS");
    let answer = options(app().middleware(EarlyAnswer(StatusCode::METHOD_NOT_ALLOWED, Some(own.clone()))).router()).await;
    assert_eq!(answer.headers()[header::ALLOW], own);
}

#[tokio::test]
async fn middleware_can_remove_the_allow_from_the_router_answer() {
    let answer = options(App::new(url::router()).middleware(RemoveAllow).router()).await;
    assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert!(!answer.headers().contains_key(header::ALLOW));
}
