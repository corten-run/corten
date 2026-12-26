// The routes that name the stages they go without (`without(..)`, docs/router-layers.md, steps 5
// and 6),
// each the same route its configuration serves without the word on a commit whose Corten has no
// words (build.rs), so a word's case counts the same request with and without it.
use corten::prelude::*;

/// An API with no allowed origin and no middleware (`words-api`).
#[cfg(corten_words)]
#[corten::routes(api = Root)]
pub mod api {
    #[route("/")]
    pub struct Root;

    /// A handler that waits once, which the deadline polls.
    #[route("/wait", get = crate::words::wait, without(deadline))]
    pub struct Wait {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    /// A short answer to a browser's coding offer.
    #[route("/coded", get = crate::words::coded, without(compression))]
    pub struct Coded {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

#[cfg(not(corten_words))]
#[corten::routes(api = Root)]
pub mod api {
    #[route("/")]
    pub struct Root;

    #[route("/wait", get = crate::words::wait)]
    pub struct Wait {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/coded", get = crate::words::coded)]
    pub struct Coded {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

/// The kit's `get` route in an API that names one allowed origin (`words-cors`).
#[cfg(corten_words)]
#[corten::routes(api = Root)]
pub mod cors {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", get = crate::words::own, without(allowed_origins))]
    pub struct Own {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

#[cfg(not(corten_words))]
#[corten::routes(api = Root)]
pub mod cors {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", get = crate::words::own)]
    pub struct Own {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

/// The kit's `post` route in an API that names one allowed origin (`words-write`).
#[cfg(corten_write_words)]
#[corten::routes(api = Root)]
pub mod write {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", post = crate::words::add, without(allowed_origins))]
    pub struct Add {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

#[cfg(not(corten_write_words))]
#[corten::routes(api = Root)]
pub mod write {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", post = crate::words::add)]
    pub struct Add {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

/// The kit's `text` route in an app without an API (`words-pages`).
#[cfg(corten_words)]
#[corten::routes]
pub mod pages {
    #[route("/text", get = crate::words::text, without(error_pages))]
    pub struct Text;
}

#[cfg(not(corten_words))]
#[corten::routes]
pub mod pages {
    #[route("/text", get = crate::words::text)]
    pub struct Text;
}

pub async fn wait(Params(at): Params<api::Wait>) -> String {
    tokio::task::yield_now().await;
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

pub async fn coded(Params(at): Params<api::Coded>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

pub async fn own(Params(at): Params<cors::Own>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

pub async fn add(Params(at): Params<write::Add>, body: String) -> String {
    let number = body.trim().parse::<i64>().unwrap_or(0);
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + number).to_string()
}

pub async fn text() -> &'static str {
    "ok"
}

/// The app a `words-*` configuration names.
pub fn app(configuration: &str) -> Option<App> {
    Some(match configuration {
        "words-api" => App::new(Routes::new()).api(api::api),
        "words-cors" => App::new(Routes::new()).api(|root| cors::api(root.allow_origin("https://probe.example"))),
        "words-write" => App::new(Routes::new()).api(|root| write::api(root.allow_origin("https://probe.example"))),
        "words-pages" => App::new(pages::router()),
        _ => return None,
    })
}
