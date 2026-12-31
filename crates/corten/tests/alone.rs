//! What the environment changes of a router served with no `App` (`Router::of`): nothing but one
//! line that says so. The environment is the process's, so each case is this test's own binary run
//! again with variables of its own, serving over a socket and printing what it answered.

use std::{collections::BTreeMap, process::Command};

use corten::{
    http::{Request, Response, StatusCode},
    prelude::*,
    security::Policy,
    ClientIp, Router, Server, Signal,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[corten::routes(api = Prices, standalone, state = Shop)]
mod prices {
    #[route("/v1")]
    pub struct Prices;

    #[route("/v1/{id}/price", get = price, post = set_price, put = set_price)]
    pub struct Price {
        pub id: u32,
    }

    #[route("/v1/address", get = address)]
    pub struct Address;

    #[route("/v1/boom", get = boom)]
    pub struct Boom;

    #[route("/v1/gone", get = gone)]
    pub struct Gone;

    #[route("/v1/slow", get = slow)]
    pub struct Slow;

    #[route("/v1/long", get = long)]
    pub struct Long;

    #[route("/v1/fixed", get = fixed, unstaged)]
    pub struct Fixed;

    #[route("/v1/named", get = long, post = set_name, without(compression, allowed_origins))]
    pub struct Named;
}

/// A second API of the same router's, inside the first, whose middleware runs before its stages'
/// routes.
#[corten::routes(api = Counted, standalone)]
mod counted {
    #[route("/v1/counted")]
    pub struct Counted;

    #[route("/v1/counted/item", get = fixed)]
    pub struct Item;
}

#[derive(Clone)]
struct Shop(&'static str);

async fn price(State(shop): State<Shop>, price: Params<prices::Price>, method: corten::http::Method) -> String {
    format!("{} {method} {}", shop.0, price.id)
}

async fn set_price(price: Params<prices::Price>, body: String) -> corten::Result<String> {
    if body.is_empty() {
        return Err(corten::Error::new("a price is not empty").with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    Ok(format!("{}={body}", price.id))
}

async fn set_name(headers: corten::http::HeaderMap) -> String {
    format!("{}", headers.contains_key("origin"))
}

async fn address(address: Option<ClientIp>) -> String {
    address.map_or("nobody".into(), |ClientIp(address)| address.to_string())
}

async fn boom() -> &'static str {
    if true {
        panic!("what went wrong inside")
    } else {
        "never"
    }
}

async fn gone() -> corten::Result<&'static str> {
    Err(corten::Error::new("the database said no"))
}

async fn slow(signal: Signal) -> &'static str {
    signal.aborted().await;
    std::future::pending().await
}

async fn long() -> String {
    "a price list ".repeat(300)
}

async fn fixed() -> &'static str {
    "fixed"
}

/// Refuses who asks it to, and marks what it lets by.
#[derive(Clone, Copy)]
struct Count;

impl Middleware for Count {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        if req.headers().contains_key("x-refuse") {
            return corten::http::IntoResponse::into_response(StatusCode::TOO_MANY_REQUESTS);
        }
        let mut answer = next.run(req).await;
        answer.headers_mut().insert("x-count", "1".parse().unwrap());
        answer
    }
}

/// Settings an app and a router alone share, the same in both. How much a router alone keeps is
/// tested in the crate's `tests::alone`: a kept answer's `Age` changes with the clock, so it is not
/// in this list.
macro_rules! composed {
    ($on:expr) => {
        $on.deadline(std::time::Duration::from_millis(100))
            .body_limit(64)
            .api(|api| prices::api(api, Shop("shop")).allow_origin("https://partner.example"))
            .api(|api| counted::api(api).middleware(Count))
    };
}

/// What each is asked, as sent: every method, status and stage a module meets. Not `OPTIONS *`,
/// which asks of the server and not of a module: an app's answer has the lines of its pages.
fn requests() -> Vec<String> {
    let mut out = Vec::new();
    let mut ask = |method: &str, path: &str, more: &str, body: &str| {
        let length =
            if body.is_empty() && method == "GET" { String::new() } else { format!("content-length: {}\r\n", body.len()) };
        let host = if more.contains("host:") { "" } else { "host: prices.example\r\n" };
        out.push(format!("{method} {path} HTTP/1.1\r\n{host}{more}{length}connection: close\r\n\r\n{body}"));
    };
    for path in [
        "/v1/7/price",
        "/v1/x/price",
        "/v1/7/price?q=1",
        "/v1",
        "/v1/none",
        "/v1/address",
        "/v1/boom",
        "/v1/gone",
        "/v1/slow",
        "/v1/long",
        "/v1/fixed",
        "/v1/named",
        "/v1/counted",
        "/v1/counted/item",
        "/v1/counted/none",
    ] {
        ask("GET", path, "", "");
        ask("GET", path, "accept-encoding: gzip, br, zstd\r\n", "");
        ask("GET", path, "accept: text/html\r\nsec-fetch-dest: document\r\n", "");
        ask("GET", path, "corten: nav\r\n", "");
        ask("GET", path, "origin: https://partner.example\r\n", "");
        ask("GET", path, "x-forwarded-for: 203.0.113.9\r\nx-refuse: 1\r\n", "");
        ask("GET", path, "host: rebound.example\r\n", "");
        ask("GET", path, "x-none: 1\r\nhost: localhost\r\nhost: prices.example\r\n", "");
        for method in ["HEAD", "POST", "PUT", "DELETE", "OPTIONS", "PURGE"] {
            ask(method, path, "", "");
            ask(method, path, "origin: https://evil.example\r\n", "");
            ask(method, path, "origin: https://partner.example\r\n", "12");
            ask(method, path, "origin: https://prices.example\r\n", "12");
        }
        ask("OPTIONS", path, "origin: https://partner.example\r\naccess-control-request-method: POST\r\n", "");
        ask("POST", path, "", &"x".repeat(65));
    }
    out.push("CONNECT prices.example:80 HTTP/1.1\r\nhost: prices.example:80\r\nconnection: close\r\n\r\n".into());
    out.push("GET /v1/fixed HTTP/1.0\r\n\r\n".into());
    out.push("GET /v1/fixed HTTP/1.1\r\nconnection: close\r\n\r\n".into());
    out
}

/// Serves `$served` and prints each answer to [`requests`], but for the time it says.
macro_rules! print_answers {
    ($served:expr) => {{
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(Server::default().serve_on(vec![listener], $served, std::future::pending()));
        for request in requests() {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut answer = Vec::new();
            stream.read_to_end(&mut answer).await.unwrap();
            // As bytes a line of text can hold: a coded body is not text.
            let answer = answer.escape_ascii().to_string();
            let mut lines: Vec<&str> = answer.split("\\r\\n").collect();
            lines.retain(|line| !line.starts_with("date: "));
            println!("answer: {} => {}", request.escape_debug(), lines.join("|"));
        }
    }};
}

const CASE: &str = "CORTEN_ALONE_CASE";

/// Not a test of its own: what [`run`] runs in another process, for the case it names.
#[tokio::test]
async fn case_in_its_own_process() {
    let Ok(case) = std::env::var(CASE) else { return };
    let policy = || Policy::new().host("prices.example").hsts();
    match case.as_str() {
        "alone" => print_answers!(composed!(Router::of(policy()))),
        "app" => print_answers!(composed!(App::new(Routes::new()).policy(policy()))),
        "from_env" => print_answers!(composed!(Router::of(Policy::from_env()))),
        "built_bare" => drop(composed!(Router::of(policy())).router()),
        "built_with_a_proxy" => drop(composed!(Router::of(policy().proxy("10.0.0.1"))).router()),
        "built_from_env" => drop(composed!(Router::of(Policy::from_env())).router()),
        "built_app" => drop(composed!(App::new(Routes::new()).policy(policy())).router()),
        case => panic!("no case {case}"),
    }
}

/// `case` in a process of its own, whose environment has `vars` and none of the others Corten reads:
/// what it printed on each of its outputs.
fn run(case: &str, vars: &[(&str, &str)]) -> (String, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "case_in_its_own_process", "--nocapture"]).env(CASE, case);
    for name in ["HOSTS", "PROXIES", "CORTEN_DEV", "HOST", "PORT"] {
        command.env_remove(name);
    }
    let output = command.envs(vars.iter().copied()).output().unwrap();
    let (out, err) = (String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap());
    assert!(output.status.success(), "{case}: {out}\n{err}");
    (out, err)
}

/// Each request [`run`]'s process was asked, with its answer.
fn answers(case: &str, vars: &[(&str, &str)]) -> BTreeMap<String, String> {
    let (out, _) = run(case, vars);
    // The harness writes the test's name before its first line.
    let lines = out.lines().filter_map(|line| line.split_once("answer: ")).filter_map(|(_, line)| line.split_once(" => "));
    let answers: BTreeMap<_, _> = lines.map(|(asked, answered)| (asked.to_owned(), answered.to_owned())).collect();
    assert_eq!(answers.len(), requests().len(), "{case}: every request has its answer\n{out}");
    answers
}

/// What an environment made to open an app does to it: any host, everyone a proxy, dev's details.
const HOSTILE: &[(&str, &str)] = &[("HOSTS", "*"), ("PROXIES", "0.0.0.0/0,::/0"), ("CORTEN_DEV", "1")];

/// Guarantee 10, and rule 6 of docs/router-layers.md: a module answers the same bytes in an app and
/// served alone, whatever the environment of the one served alone says.
#[test]
fn a_module_answers_the_same_bytes_alone_as_in_an_app_whatever_the_environment() {
    let app = answers("app", &[]);
    let alone = answers("alone", HOSTILE);
    for (asked, answered) in &app {
        assert_eq!(&alone[asked], answered, "{asked}");
    }
    // The list reaches what it is there to compare.
    for status in ["200", "204", "400", "403", "404", "405", "413", "421", "422", "429", "500", "501", "503"] {
        assert!(
            alone.values().any(|answer| answer.starts_with(&format!("HTTP/1.1 {status} "))),
            "no request is answered {status}"
        );
    }
    assert!(alone.values().all(|answer| !answer.contains("the database said no")), "no detail of a failure, as under corten dev");
    // And the environment is one that opens what reads it.
    let opened = answers("app", HOSTILE);
    let moved = |status: &str| app.iter().any(|(asked, was)| was.starts_with(status) && !opened[asked].starts_with(status));
    assert!(moved("HTTP/1.1 421 "), "HOSTS=* opens the app");
    assert!(opened.values().any(|answer| answer.contains("203.0.113.9")), "PROXIES is followed by the app");
    assert!(opened.values().any(|answer| answer.contains("the database said no")), "CORTEN_DEV shows the app's failures");
}

/// `Policy::from_env` is how a router alone reads the two a deploy sets, and `CORTEN_DEV` is not one.
#[test]
fn a_policy_from_the_environment_reads_its_hosts_and_proxies() {
    let vars = &[("HOSTS", " prices.example , .shop.example,"), ("PROXIES", "127.0.0.1"), ("CORTEN_DEV", "1")];
    let read = answers("from_env", vars);
    let of = |start: &str, holds: &str| {
        read.iter().find(|(asked, _)| asked.starts_with(start) && asked.contains(holds)).unwrap_or_else(|| panic!("{start}")).1
    };
    assert!(of("GET /v1/fixed ", "host: prices.example").contains(" 200 "));
    assert!(of("GET /v1/fixed ", "host: rebound.example").contains(" 421 "));
    assert!(of("GET /v1/address ", "x-forwarded-for").ends_with("203.0.113.9"));
    assert!(read.values().all(|answer| !answer.contains("the database said no")));
    // With neither set it is the default policy, which names no host.
    let closed = answers("from_env", &[]);
    assert!(closed
        .iter()
        .filter(|(asked, _)| asked.contains("host: prices.example"))
        .all(|(_, answer)| !answer.contains(" 200 ")));
}

/// One line where a deploy names proxies that the router does not follow, and none where it does.
#[test]
fn a_router_alone_says_once_that_it_does_not_read_proxies() {
    let said = |case: &str, vars: &[(&str, &str)]| run(case, vars).1.matches("corten: PROXIES is set").count();
    let set = &[("PROXIES", "10.0.0.1")];
    assert_eq!(said("built_bare", set), 1);
    assert_eq!(said("built_with_a_proxy", set), 0, "its policy names one");
    assert_eq!(said("built_from_env", set), 0, "its policy read it");
    assert_eq!(said("built_app", set), 0, "an app reads it");
    assert_eq!(said("built_bare", &[]), 0);
    assert_eq!(said("built_bare", &[("PROXIES", " , ")]), 0, "it names none");
    assert_eq!(said("built_bare", &[("HOSTS", "*"), ("CORTEN_DEV", "1")]), 0);
}
