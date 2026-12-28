// The composition cases (typed-chains experiment): the same two short answers from an area and
// from an API, with the middleware given in different shapes. A binary of its own, so the kit's
// ordinary probe is the one main builds.
//
// Usage: <bin> <port> chain-<app|area|api>-<shape>
//   0: none. s1 s2 s3 s5: given one at a time. t2 t3 t5: given as one tuple. p2 p3 p5: one value
//   of nested pairs, what joining each to a typed chain gives. unit: `()`. stamp: reads a header
//   and sets one on the answer; stamp-t: Pass and it in one tuple. nested: an inner area (API)
//   with one, in an outer one with one. beside: a route outside the area (API) with one.
use corten::http::{HeaderValue, Request, Response};
use corten::prelude::*;

#[corten::routes]
mod pages {
    #[route("/text", get = crate::text)]
    pub struct Text;
}

#[corten::routes(area = Shop)]
mod shop {
    #[route("/shop", get = crate::text)]
    pub struct Shop;
}

#[corten::routes(area = Desk)]
mod desk {
    #[route("/shop/desk", get = crate::text)]
    pub struct Desk;
}

#[corten::routes(api = Root)]
mod api {
    #[route("/api")]
    pub struct Root;

    #[route("/api/sum", get = crate::sum, post = crate::sum)]
    pub struct Sum {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/api/read/{id}", get = crate::read)]
    pub struct Read {
        pub id: u32,
    }
}

#[corten::routes(api = Inner)]
mod inner {
    #[route("/api/inner")]
    pub struct Inner;

    #[route("/api/inner/sum", get = crate::inner_sum)]
    pub struct InnerSum {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }
}

async fn text() -> &'static str {
    "ok"
}

async fn sum(Params(at): Params<api::Sum>, body: String) -> String {
    let number = if body.is_empty() { 0 } else { body.trim().parse().unwrap_or(0) };
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + number).to_string()
}

async fn inner_sum(Params(at): Params<inner::InnerSum>, body: String) -> String {
    let number = if body.is_empty() { 0 } else { body.trim().parse().unwrap_or(0) };
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + number).to_string()
}

async fn read(Params(at): Params<api::Read>) -> Json<u32> {
    Json(at.id)
}

/// Passes the request on. A type for each number, as an app's steps are.
struct Pass<const N: u8>;

impl<const N: u8> Middleware for Pass<N> {
    async fn call(&self, req: Request, next: impl corten::Next) -> Response {
        next.run(req).await
    }
}

/// Reads a header of the request and sets one on the answer.
struct Stamp;

impl Middleware for Stamp {
    async fn call(&self, req: Request, next: impl corten::Next) -> Response {
        let known = req.headers().get("x-request-id").is_some();
        let mut res = next.run(req).await;
        res.headers_mut().insert("x-request-id", HeaderValue::from_static(if known { "given" } else { "made" }));
        res
    }
}

const A: Pass<1> = Pass;
const B: Pass<2> = Pass;
const C: Pass<3> = Pass;
const D: Pass<4> = Pass;
const E: Pass<5> = Pass;

/// `$on` (an `Area` or `Api`) with the middleware of `$shape`.
macro_rules! given {
    ($on:expr, $shape:expr) => {
        match $shape {
            "0" => $on,
            "unit" => $on.middleware(()),
            "s1" => $on.middleware(A),
            "s2" => $on.middleware(A).middleware(B),
            "s3" => $on.middleware(A).middleware(B).middleware(C),
            "s5" => $on.middleware(A).middleware(B).middleware(C).middleware(D).middleware(E),
            "t2" => $on.middleware((A, B)),
            "t3" => $on.middleware((A, B, C)),
            "t5" => $on.middleware((A, B, C, D, E)),
            "p2" => $on.middleware((A, B)),
            "p3" => $on.middleware(((A, B), C)),
            "p5" => $on.middleware(((((A, B), C), D), E)),
            "stamp" => $on.middleware(Stamp),
            "stamp-t" => $on.middleware((A, Stamp)),
            other => panic!("no shape {other}"),
        }
    };
}

async fn serve<M: Middleware>(port: u16, name: &str, app: App<M>) -> Result<(), Box<dyn std::error::Error>> {
    let socket = tokio::net::TcpSocket::new_v4()?;
    socket.set_reuseaddr(true)?;
    socket.bind(([127, 0, 0, 1], port).into())?;
    let listener = socket.listen(4096)?;
    let own = if std::env::var_os("PROBE_OWN_HTTP1").is_some() { "on" } else { "off" };
    eprintln!("READY {name} on {port} own_http1={own}");
    Ok(corten::serve_on(vec![listener], app).await?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = args[1].parse()?;
    let name = args[2].as_str();
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let found = if maps.contains("libjemalloc") { "jemalloc" } else { "glibc" };
    eprintln!("ALLOCATOR {found}");
    if std::env::var("PROBE_ALLOCATOR").is_ok_and(|asked| asked != found) {
        return Err("another allocator".into());
    }
    let (scope, shape) = name.strip_prefix("chain-").and_then(|rest| rest.split_once('-')).ok_or("chain-<scope>-<shape>")?;
    let bare = || App::new(pages::router()).area(shop::area).api(api::api);
    match (scope, shape) {
        ("area", "nested") => {
            let app = App::new(pages::router()).area(|on| shop::area(on).middleware(A)).area(|on| desk::area(on).middleware(B)).api(api::api);
            serve(port, name, app).await
        }
        ("api", "nested") => {
            let app = App::new(pages::router()).area(shop::area).api(|on| api::api(on).middleware(A)).api(|on| inner::api(on).middleware(B));
            serve(port, name, app).await
        }
        ("area", shape) => {
            let shape = if shape == "beside" { "s1" } else { shape };
            serve(port, name, App::new(pages::router()).area(|on| given!(shop::area(on), shape)).api(api::api)).await
        }
        ("api", shape) => {
            let shape = if shape == "beside" { "s1" } else { shape };
            serve(port, name, App::new(pages::router()).area(shop::area).api(|on| given!(api::api(on), shape))).await
        }
        ("app", "s1") => serve(port, name, bare().middleware(A)).await,
        ("app", "t2") => serve(port, name, bare().middleware((A, B))).await,
        ("app", "t3") => serve(port, name, bare().middleware((A, B, C))).await,
        ("app", "t5") => serve(port, name, bare().middleware((A, B, C, D, E))).await,
        ("app", "stamp") => serve(port, name, bare().middleware(Stamp)).await,
        _ => Err("no such configuration".into()),
    }
}