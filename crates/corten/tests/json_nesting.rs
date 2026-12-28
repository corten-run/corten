//! A JSON body, a form, or an agent tool's input, whose type holds itself is read or refused on the
//! 2 MiB stack a Tokio worker has, however much of it the compiler gives a level: how deep it reads
//! is the build's. In a file of its own, since a process that runs out of stack ends.
#![cfg(feature = "json")]
#![allow(dead_code)]

use corten::{
    http::{header, Body, Request},
    App, FromJson, Json,
};
use http_body_util::BodyExt;
use tower::ServiceExt;

/// A Tokio worker's stack, and twice that in a debug build, whose eight levels that are never
/// refused take more than a worker has for the widest types here.
const STACK: usize = if cfg!(debug_assertions) { 4 << 20 } else { 2 << 20 };

/// A struct of `Option<String>` fields that holds itself, read by Corten's reader (`$derived`)
/// and by serde_json (`$hand`).
macro_rules! wide {
    ($derived:ident, $hand:ident, $($field:ident)*) => {
        #[derive(FromJson)]
        pub struct $derived {
            $($field: Option<String>,)*
            next: Option<Box<$derived>>,
        }

        #[derive(serde::Deserialize)]
        pub struct $hand {
            $($field: Option<String>,)*
            next: Option<Box<$hand>>,
        }
        impl FromJson for $hand {}
    };
}

wide!(Derived120, Hand120,
    f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 f13 f14 f15 f16 f17 f18 f19 f20 f21 f22 f23 f24
    f25 f26 f27 f28 f29 f30 f31 f32 f33 f34 f35 f36 f37 f38 f39 f40 f41 f42 f43 f44 f45 f46 f47
    f48 f49 f50 f51 f52 f53 f54 f55 f56 f57 f58 f59 f60 f61 f62 f63 f64 f65 f66 f67 f68 f69 f70
    f71 f72 f73 f74 f75 f76 f77 f78 f79 f80 f81 f82 f83 f84 f85 f86 f87 f88 f89 f90 f91 f92 f93
    f94 f95 f96 f97 f98 f99 f100 f101 f102 f103 f104 f105 f106 f107 f108 f109 f110 f111 f112
    f113 f114 f115 f116 f117 f118 f119
);

/// `$then!` with `$head`, then 300 field names.
macro_rules! with_300 {
    ($then:ident $head:tt) => {
        $then! { $head
            f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 f13 f14 f15 f16 f17 f18 f19 f20 f21 f22
            f23 f24 f25 f26 f27 f28 f29 f30 f31 f32 f33 f34 f35 f36 f37 f38 f39 f40 f41 f42 f43
            f44 f45 f46 f47 f48 f49 f50 f51 f52 f53 f54 f55 f56 f57 f58 f59 f60 f61 f62 f63 f64
            f65 f66 f67 f68 f69 f70 f71 f72 f73 f74 f75 f76 f77 f78 f79 f80 f81 f82 f83 f84 f85
            f86 f87 f88 f89 f90 f91 f92 f93 f94 f95 f96 f97 f98 f99 f100 f101 f102 f103 f104
            f105 f106 f107 f108 f109 f110 f111 f112 f113 f114 f115 f116 f117 f118 f119 f120
            f121 f122 f123 f124 f125 f126 f127 f128 f129 f130 f131 f132 f133 f134 f135 f136
            f137 f138 f139 f140 f141 f142 f143 f144 f145 f146 f147 f148 f149 f150 f151 f152
            f153 f154 f155 f156 f157 f158 f159 f160 f161 f162 f163 f164 f165 f166 f167 f168
            f169 f170 f171 f172 f173 f174 f175 f176 f177 f178 f179 f180 f181 f182 f183 f184
            f185 f186 f187 f188 f189 f190 f191 f192 f193 f194 f195 f196 f197 f198 f199 f200
            f201 f202 f203 f204 f205 f206 f207 f208 f209 f210 f211 f212 f213 f214 f215 f216
            f217 f218 f219 f220 f221 f222 f223 f224 f225 f226 f227 f228 f229 f230 f231 f232
            f233 f234 f235 f236 f237 f238 f239 f240 f241 f242 f243 f244 f245 f246 f247 f248
            f249 f250 f251 f252 f253 f254 f255 f256 f257 f258 f259 f260 f261 f262 f263 f264
            f265 f266 f267 f268 f269 f270 f271 f272 f273 f274 f275 f276 f277 f278 f279 f280
            f281 f282 f283 f284 f285 f286 f287 f288 f289 f290 f291 f292 f293 f294 f295 f296
            f297 f298 f299
        }
    };
}

macro_rules! wide_300 {
    (($derived:ident, $hand:ident) $($field:ident)*) => { wide!($derived, $hand, $($field)*); };
}
with_300!(wide_300(Derived300, Hand300));

/// A struct of `Option<String>` fields that nothing but the one type beside it holds, so that an
/// optimized build puts the reading of it into that type's own.
macro_rules! leaf {
    (($name:ident, $derive:path, $($more:ident)*) $($field:ident)*) => {
        #[derive($derive)]
        pub struct $name {
            $($field: Option<String>,)*
            $($more: Option<[Option<String>; 32]>,)*
        }
    };
}
with_300!(leaf(Hero, serde::Deserialize,));
with_300!(leaf(Side, FromJson, a0 a1 a2 a3 a4 a5 a6 a7 a8 a9));

/// A search filter: lists of itself, and a condition for each of 20 columns, held inline.
macro_rules! filter {
    ($filter:ident, $condition:ident, $derive:path, [$($column:ident)*], [$($test:ident)*]) => {
        #[derive($derive)]
        pub struct $condition {
            $($test: Option<String>,)*
        }

        #[derive($derive)]
        pub struct $filter {
            #[serde(default)]
            and: Vec<$filter>,
            #[serde(default)]
            or: Vec<$filter>,
            not: Option<Box<$filter>>,
            $($column: Option<$condition>,)*
        }
    };
}

filter!(DerivedFilter, DerivedCondition, FromJson,
    [c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 c10 c11 c12 c13 c14 c15 c16 c17 c18 c19],
    [o0 o1 o2 o3 o4 o5 o6 o7]);
filter!(HandFilter, HandCondition, serde::Deserialize,
    [c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 c10 c11 c12 c13 c14 c15 c16 c17 c18 c19],
    [o0 o1 o2 o3 o4 o5 o6 o7]);
impl FromJson for HandFilter {}

/// A page's blocks: 16 bytes, whose reading an optimized build may give the frame of the large type
/// in one of them (this repository's release profile does).
#[derive(serde::Deserialize)]
pub enum Block {
    End,
    Not(Box<Block>),
    Hero(Box<Hero>),
}
impl FromJson for Block {}

/// A search expression over columns, 32 bytes.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Expression {
    End,
    And(Vec<Expression>),
    Not(Box<Expression>),
    Or(Vec<Expression>),
    Leaf(Box<Columns>),
}
impl FromJson for Expression {}

macro_rules! columns {
    ([$($column:ident)*] [$($test:ident)*]) => {
        #[derive(serde::Deserialize)]
        pub struct Column {
            $($test: Option<String>,)*
        }

        #[derive(serde::Deserialize)]
        pub struct Columns {
            $($column: Option<Column>,)*
        }
    };
}
columns!(
    [c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 c10 c11 c12 c13 c14 c15 c16 c17 c18 c19]
    [o0 o1 o2 o3 o4 o5 o6 o7]
);

/// 16 bytes, with 300 fields and ten arrays behind a pointer, read by Corten's reader.
#[derive(FromJson)]
pub struct Beside {
    hero: Option<Box<Side>>,
    next: Option<Box<Beside>>,
}

/// Thirteen optional arrays, 10,008 bytes a level, held in a `BTreeMap` and read over the
/// container's default.
macro_rules! mapped {
    ($($field:ident)*) => {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        pub struct Mapped {
            $($field: Option<[Option<String>; 32]>,)*
            kids: std::collections::BTreeMap<String, Mapped>,
        }
        impl FromJson for Mapped {}
    };
}
mapped! { a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 a10 a11 a12 }

/// A form whose rows are itself, of 15 KiB, as 600 `Option<String>` fields take.
macro_rules! rows {
    ($($field:ident)*) => {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        pub struct Rows {
            $($field: Option<[Option<String>; 32]>,)*
            note: Option<String>,
            kids: std::collections::BTreeMap<u32, Rows>,
        }
    };
}
rows! { a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 a10 a11 a12 a13 a14 a15 a16 a17 a18 a19 }

/// A derived form, whose own depth is fixed when it compiles, with a field of a type that holds
/// itself.
#[derive(corten::Fields)]
pub struct Search {
    name: String,
    #[serde(default)]
    tags: Option<Tags>,
}

#[derive(serde::Deserialize)]
pub struct Tags(Vec<Tags>);

/// 14 KiB made from a list of itself: a route's parameter that is read through 32 of them.
#[derive(serde::Deserialize)]
#[serde(from = "Vec<Listed>")]
pub struct Listed([u64; 1792]);

impl From<Vec<Listed>> for Listed {
    fn from(list: Vec<Listed>) -> Self {
        Listed([list.len() as u64; 1792])
    }
}

impl std::fmt::Display for Listed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0[0].fmt(f)
    }
}

/// A comment and the ones under it, as an app writes one.
#[derive(FromJson)]
pub struct Comment {
    id: Option<u64>,
    author: Option<String>,
    text: Option<String>,
    sent: Option<String>,
    likes: Option<u32>,
    #[serde(default)]
    replies: Vec<Comment>,
}

/// A handler that reads its body as each type.
macro_rules! handlers {
    ($($name:ident: $body:ty,)*) => {$(
        async fn $name(_: Json<$body>) -> &'static str {
            "read"
        }
    )*};
}

handlers! {
    derived_120: Derived120,
    hand_120: Hand120,
    derived_300: Derived300,
    hand_300: Hand300,
    mapped: Mapped,
    derived_filter: DerivedFilter,
    hand_filter: HandFilter,
    block: Block,
    expression: Expression,
    beside: Beside,
    comment: Comment,
}

async fn rows(_: corten::Form<Rows>) -> &'static str {
    "read"
}

async fn search(_: corten::Form<Search>) -> &'static str {
    "read"
}

async fn listed(_: corten::Params<url::Listed>) -> &'static str {
    "read"
}

#[corten::routes]
mod url {
    #[route("/derived-120", post = crate::derived_120)]
    pub struct Derived120;

    #[route("/hand-120", post = crate::hand_120)]
    pub struct Hand120;

    #[route("/derived-300", post = crate::derived_300)]
    pub struct Derived300;

    #[route("/hand-300", post = crate::hand_300)]
    pub struct Hand300;

    #[route("/derived-filter", post = crate::derived_filter)]
    pub struct DerivedFilter;

    #[route("/hand-filter", post = crate::hand_filter)]
    pub struct HandFilter;

    #[route("/mapped", post = crate::mapped)]
    pub struct Mapped;

    #[route("/block", post = crate::block)]
    pub struct Block;

    #[route("/expression", post = crate::expression)]
    pub struct Expression;

    #[route("/beside", post = crate::beside)]
    pub struct Beside;

    #[route("/rows", post = crate::rows)]
    pub struct Rows;

    #[route("/search", post = crate::search)]
    pub struct Search;

    #[route("/comment", post = crate::comment)]
    pub struct Comment;

    #[route("/listed", get = crate::listed)]
    pub struct Listed {
        pub list: Option<crate::Listed>,
    }
}

const REFUSED: &str = "a value nested more than 8 levels deep is read with at most 1 MiB of stack";

/// `body` posted to `path` of the app on a thread with [`STACK`]: the status and the answer.
fn post(app: fn() -> App, path: &str, body: String) -> (u16, String) {
    let json = Request::post(path).header(header::CONTENT_TYPE, "application/json");
    ask(app, json.body(Body::from(body)).unwrap())
}

/// The app's answer to `req` on a thread with [`STACK`].
fn ask(app: fn() -> App, mut req: Request<Body>) -> (u16, String) {
    let run = move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async move {
            req.headers_mut().insert(header::HOST, "localhost".parse().unwrap());
            let res = app().dev(false).router().oneshot(req).await.unwrap();
            let status = res.status().as_u16();
            (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
        })
    };
    std::thread::Builder::new().stack_size(STACK).spawn(run).unwrap().join().unwrap()
}

/// `n` values inside one another.
fn nested(n: usize, open: &str, close: &str) -> String {
    ended(n, open, "{}", close)
}

fn ended(n: usize, open: &str, end: &str, close: &str) -> String {
    open.repeat(n - 1) + end + &close.repeat(n - 1)
}

const NEXT: (&str, &str, &str) = ("{\"next\":", "{}", "}");
const NOT: (&str, &str, &str) = ("{\"not\":", "{}", "}");
const KIDS: (&str, &str, &str) = ("{\"kids\":{\"a\":", "{}", "}}");
const AND: (&str, &str, &str) = ("{\"and\":[", "{}", "]}");

/// How deep `path` reads of `most` levels: each depth is read or refused with [`REFUSED`], and one
/// past a refused one is refused.
fn deepest(app: fn() -> App, path: &str, (open, end, close): (&str, &str, &str), most: usize) -> usize {
    let reads = |levels: usize| {
        let (status, text) = post(app, path, ended(levels, open, end, close));
        match status {
            200 => assert_eq!(text, "read", "{path}: {levels} levels"),
            400 => assert!(text.contains(REFUSED), "{path}: {levels} levels: {text}"),
            _ => panic!("{path}: {levels} levels: {status} {text}"),
        }
        status == 200
    };
    if reads(most) {
        return most;
    }
    let (mut fits, mut past) = (0, most);
    while past - fits > 1 {
        let middle = (fits + past) / 2;
        if reads(middle) {
            fits = middle;
        } else {
            past = middle;
        }
    }
    fits
}

#[test]
fn a_body_whose_type_holds_itself_is_read_or_refused_on_a_workers_stack() {
    let routes: fn() -> App = || App::new(url::router());
    for (path, shape, most) in [
        ("/derived-120", NEXT, 127),
        ("/hand-120", NEXT, 127),
        ("/derived-300", NEXT, 127),
        ("/hand-300", NEXT, 127),
        ("/derived-filter", NOT, 127),
        ("/hand-filter", NOT, 127),
        ("/mapped", KIDS, 63),
        // An object and an array a level.
        ("/derived-filter", AND, 64),
        ("/hand-filter", AND, 64),
        ("/block", ("{\"Not\":", "\"End\"", "}"), 127),
        ("/expression", ("{\"not\":", "\"end\"", "}"), 127),
        ("/expression", ("{\"and\":[", "\"end\"", "]}"), 64),
        ("/beside", NEXT, 127),
    ] {
        // Two of the levels never refused are a struct and the map or the list that holds it.
        let least = if most > 64 { 8 } else { 4 };
        let levels = deepest(routes, path, shape, most);
        assert!(levels >= least, "{path}: {levels} levels");
    }
}

/// A type of a few fields still reads as deep as an app nests one, in a debug build too.
#[test]
fn an_ordinary_type_reads_dozens_of_levels() {
    let routes: fn() -> App = || App::new(url::router());
    let comment = r#"{"id":1,"author":"Ada","text":"hi","sent":"today","likes":2,"replies":["#;
    for levels in [1, 9, 40] {
        let body = ended(levels, comment, "{}", "]}");
        assert_eq!(post(routes, "/comment", body), (200, "read".to_owned()), "{levels} levels");
    }
}

/// A derived form's field whose type holds itself, which reads one value again and again.
#[test]
fn a_derived_forms_field_that_holds_itself_is_refused_on_a_workers_stack() {
    let routes: fn() -> App = || App::new(url::router());
    for (body, expected) in [("name=a", 200), ("name=a&tags=1", 422)] {
        let form = Request::post("/search").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        let (status, text) = ask(routes, form.body(Body::from(body)).unwrap());
        assert_eq!(status, expected, "{body}: {text}");
        assert_eq!(text.contains("a value nests at most 32 types deep"), expected == 422, "{body}: {text}");
    }
}

/// The rows of a form and a route's own parameter, by the same rule.
#[test]
fn a_form_and_a_parameter_that_hold_themselves_are_refused_on_a_workers_stack() {
    let routes: fn() -> App = || App::new(url::router());
    for (rows, expected) in [(3, 200), (16, 422)] {
        let form = Request::post("/rows").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        let (status, text) = ask(routes, form.body(Body::from("kids[0].".repeat(rows) + "note=x")).unwrap());
        assert_eq!(status, expected, "{rows} rows: {text}");
        assert_eq!(text.contains("levels deep is read with at most 1 MiB of stack"), expected == 422, "{rows} rows: {text}");
    }
    let (status, text) = ask(routes, Request::get("/listed?list=1").body(Body::empty()).unwrap());
    assert_eq!(status, 400, "{text}");
    assert!(text.contains("types deep"), "{text}");
}

#[cfg(feature = "agent")]
mod tool {
    use corten::{
        agent::{ToolError, Tools},
        Routes,
    };

    use super::*;

    #[derive(corten::ToJson)]
    pub struct Done {
        ok: bool,
    }

    #[corten::routes(api = Mcp)]
    mod mcp {
        #[route("/mcp")]
        pub struct Mcp;
    }

    fn app() -> App {
        let tools = Tools::new("nesting", "1")
            .tool("wide", "Reads 120 fields.", |(), _: Derived120| async { Ok::<_, ToolError>(Done { ok: true }) })
            .tool("filter", "Reads a filter.", |(), _: DerivedFilter| async { Ok::<_, ToolError>(Done { ok: true }) });
        App::new(Routes::new()).api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route::<()>()))
    }

    /// A tool's input is read from the message, by the same rule.
    #[test]
    fn a_tools_input_is_read_or_refused_on_a_workers_stack() {
        for (tool, (open, end, close)) in [("wide", NEXT), ("filter", NOT)] {
            // 120 levels: the message is itself read at most 127 levels deep.
            for levels in [8, 40, 80, 120] {
                let input = ended(levels, open, end, close);
                let message = format!(
                    r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{input}}}}}"#
                );
                let (status, text) = post(app, "/mcp", message);
                assert_eq!(status, 200, "{tool}: {levels} levels: {text}");
                let reads = text.contains(r#""ok":true"#);
                assert!(reads || (levels > 8 && text.contains(REFUSED)), "{tool}: {levels} levels: {text}");
            }
        }
    }
}
