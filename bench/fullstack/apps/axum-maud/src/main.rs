//! Corten's card-market pages with a router and a template macro alone: axum routes, Maud
//! templates with aspnet's markup, and htmx for the alert form, "show all" and navigation. The
//! item as JSON, and the live benchmark's stream and publisher. With PROFILE=matched it adds the
//! matched tier's production profile that tower-http has a layer for (bench/fullstack/README.md,
//! "The matched tier"); the rest of the profile axum and tower-http have nothing for.
mod catalog;
mod catalog_page;
mod items;
mod marketplace;
mod marketplace_page;
mod model;
mod native_pool;
mod pages;
mod record_http;

use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    Form, Json, Router,
    extract::{Path, Query, State, rejection::PathRejection},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures_util::{Stream, stream};
use maud::Markup;
use serde::Deserialize;
use tokio::sync::broadcast::{self, error::RecvError};
use tower_http::{
    compression::CompressionLayer, limit::RequestBodyLimitLayer, services::ServeDir, set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
};

use crate::{
    items::{ApiError, Items},
    model::{ItemView, alert_message},
};

struct App {
    items: Items,
    /// Every `POST /live/publish` body, for each open `GET /live/prices` stream.
    prices: broadcast::Sender<String>,
}

type AppState = State<Arc<App>>;

const DOCUMENT_CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data: https:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";
const DOCUMENT_PERMISSIONS: &str =
    "accelerometer=(), camera=(), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), usb=()";

#[tokio::main]
async fn main() {
    // Load the fixture (if any) before listening, like the other apps.
    catalog::source::init();
    marketplace::source::init();
    let app = Arc::new(App { items: Items::from_env(), prices: broadcast::channel(1024).0 });
    let profile = std::env::var("PROFILE");
    let matched_profile = profile.as_deref() == Ok("matched");
    let catalog_lean = profile.as_deref() == Ok("catalog-lean");
    let routes = Router::new()
        .route("/", get(home))
        .route("/items/{id}", get(item_page).post(create_alert))
        .route("/api/items/{id}", get(item_json))
        .route("/catalog/{id}", get(move |id, query| catalog_page(id, query, catalog_lean)))
        .route("/api/catalog/{id}", get(catalog_json).fallback(async || record_http::problem(StatusCode::METHOD_NOT_ALLOWED)))
        .route("/marketplace/{locale}/{id}", get(marketplace_page::get).post(marketplace_page::post))
        .route(
            "/api/marketplace/{id}",
            get(marketplace_page::json).fallback(async || record_http::problem(StatusCode::METHOD_NOT_ALLOWED)),
        )
        .route("/live/prices", get(live_prices))
        .route("/live/publish", post(live_publish))
        .fallback(async || not_found());
    // The profile's cache policy is the pages' and the JSON's, not the static files'.
    let routes = if matched_profile {
        routes.layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache")))
    } else {
        routes
    };
    let router = routes.nest_service("/static", ServeDir::new("static")).with_state(app);
    let router = if matched_profile { matched(router) } else { router };
    let port: u16 = std::env::var("PORT").map_or(8080, |p| p.parse().expect("PORT is a port number"));
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.expect("bind PORT");
    axum::serve(listener, router).await.expect("server");
}

/// The rest of the matched tier's production profile, as far as tower-http's layers go: the
/// security headers on every answer, compression when asked, a 503 past a 10 second
/// deadline (card-market's), and request bodies of at most 2 MiB (axum's own extractor limit).
fn matched(router: Router) -> Router {
    let header =
        |name: HeaderName, value: &'static str| SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value));
    router
        .layer(TimeoutLayer::with_status_code(StatusCode::SERVICE_UNAVAILABLE, Duration::from_secs(10)))
        .layer(RequestBodyLimitLayer::new(2 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(header(header::CONTENT_SECURITY_POLICY, DOCUMENT_CSP))
        .layer(header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(header::REFERRER_POLICY, "strict-origin-when-cross-origin"))
        .layer(header(header::X_FRAME_OPTIONS, "DENY"))
        .layer(header(HeaderName::from_static("cross-origin-opener-policy"), "same-origin"))
        .layer(header(HeaderName::from_static("permissions-policy"), DOCUMENT_PERMISSIONS))
}

async fn home(State(app): AppState) -> Markup {
    pages::home(&app.items.shelf())
}

#[derive(Deserialize)]
struct CatalogQuery {
    #[serde(default)]
    field: String,
}

async fn catalog_page(Path(id): Path<String>, Query(query): Query<CatalogQuery>, catalog_lean: bool) -> Response {
    match catalog::source::get(&id).await {
        Ok(Some(record)) => {
            let page = catalog_page::render(&record, &query.field);
            if !catalog_lean {
                return page.into_response();
            }
            let headers = [
                (header::CONTENT_SECURITY_POLICY, DOCUMENT_CSP),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
                (header::X_FRAME_OPTIONS, "DENY"),
                (HeaderName::from_static("cross-origin-opener-policy"), "same-origin"),
                (HeaderName::from_static("permissions-policy"), DOCUMENT_PERMISSIONS),
                (header::CACHE_CONTROL, "private, no-cache"),
            ]
            .map(|(name, value)| (name, HeaderValue::from_static(value)));
            (headers, page).into_response()
        }
        Ok(None) => not_found(),
        Err(_) => (StatusCode::BAD_GATEWAY, "The catalog API did not answer.").into_response(),
    }
}

async fn catalog_json(id: Result<Path<String>, PathRejection>) -> Response {
    let Ok(Path(id)) = id else { return record_http::problem(StatusCode::BAD_REQUEST) };
    match catalog::source::get_native_json(&id).await {
        Ok(Some(record)) => Json(record).into_response(),
        Ok(None) => record_http::problem(StatusCode::NOT_FOUND),
        Err(_) => record_http::problem(StatusCode::BAD_GATEWAY),
    }
}

#[derive(Deserialize)]
struct ItemQuery {
    offers: Option<String>,
}

async fn item_page(State(app): AppState, Path(id): Path<String>, Query(query): Query<ItemQuery>) -> Result<Response, ApiError> {
    let Some(item) = app.items.get(&id).await? else { return Ok(not_found()) };
    // A GET's query is not a submission, so a link cannot make the page show a message.
    Ok(pages::item(&item, query.offers.as_deref() == Some("all"), "").into_response())
}

/// The price alert form's fields.
#[derive(Deserialize)]
struct AlertForm {
    title: Option<String>,
    email: Option<String>,
    target_price: Option<String>,
}

async fn create_alert(
    State(app): AppState,
    Path(id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<AlertForm>,
) -> Result<Response, ApiError> {
    let Some(item) = app.items.get(&id).await? else { return Ok(not_found()) };
    let message = alert_message(
        form.title.as_deref().unwrap_or(""),
        form.email.as_deref().unwrap_or(""),
        form.target_price.as_deref().unwrap_or(""),
    );
    // htmx swaps only the message; without JavaScript the whole page comes back.
    if headers.contains_key("hx-request") {
        return Ok(pages::alert_message(&message).into_response());
    }
    Ok(pages::item(&item, false, &message).into_response())
}

/// `GET /api/items/{id}`: the item as JSON for other services, the same data the page renders.
async fn item_json(State(app): AppState, Path(id): Path<String>) -> Result<Response, ApiError> {
    Ok(match app.items.get(&id).await? {
        Some(item) => Json::<Arc<ItemView>>(item).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    })
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, pages::not_found()).into_response()
}

/// The live benchmark (bench/live): a server-sent event stream of every published price.
async fn live_prices(State(app): AppState) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let prices = stream::unfold(app.prices.subscribe(), |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(data) => return Some((Ok(Event::default().data(data)), rx)),
                // A slow client skips what it missed rather than holding the others back.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(prices).keep_alive(KeepAlive::default())
}

async fn live_publish(State(app): AppState, body: String) -> StatusCode {
    // No open streams is not an error.
    let _ = app.prices.send(body);
    StatusCode::NO_CONTENT
}
