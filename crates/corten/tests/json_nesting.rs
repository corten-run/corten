//! A JSON body, or an agent tool's input, whose type holds itself is read or refused on the 2 MiB
//! stack a Tokio worker has, however much the type weighs: refused past 8 levels and 96 KiB, and
//! read up to there. A debug build takes several times the stack, so it is given more; the release
//! build is the one this holds. In a file of its own, since a process that runs out of stack ends.
#![cfg(feature = "json")]
#![allow(dead_code)]

use corten::{
    http::{header, Body, Request},
    App, FromJson, Json,
};
use http_body_util::BodyExt;
use tower::ServiceExt;

/// A Tokio worker's stack, in a release build.
const STACK: usize = if cfg!(debug_assertions) { 16 << 20 } else { 2 << 20 };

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

wide!(Derived300, Hand300,
    f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 f13 f14 f15 f16 f17 f18 f19 f20 f21 f22 f23 f24
    f25 f26 f27 f28 f29 f30 f31 f32 f33 f34 f35 f36 f37 f38 f39 f40 f41 f42 f43 f44 f45 f46 f47
    f48 f49 f50 f51 f52 f53 f54 f55 f56 f57 f58 f59 f60 f61 f62 f63 f64 f65 f66 f67 f68 f69 f70
    f71 f72 f73 f74 f75 f76 f77 f78 f79 f80 f81 f82 f83 f84 f85 f86 f87 f88 f89 f90 f91 f92 f93
    f94 f95 f96 f97 f98 f99 f100 f101 f102 f103 f104 f105 f106 f107 f108 f109 f110 f111 f112
    f113 f114 f115 f116 f117 f118 f119 f120 f121 f122 f123 f124 f125 f126 f127 f128 f129 f130
    f131 f132 f133 f134 f135 f136 f137 f138 f139 f140 f141 f142 f143 f144 f145 f146 f147 f148
    f149 f150 f151 f152 f153 f154 f155 f156 f157 f158 f159 f160 f161 f162 f163 f164 f165 f166
    f167 f168 f169 f170 f171 f172 f173 f174 f175 f176 f177 f178 f179 f180 f181 f182 f183 f184
    f185 f186 f187 f188 f189 f190 f191 f192 f193 f194 f195 f196 f197 f198 f199 f200 f201 f202
    f203 f204 f205 f206 f207 f208 f209 f210 f211 f212 f213 f214 f215 f216 f217 f218 f219 f220
    f221 f222 f223 f224 f225 f226 f227 f228 f229 f230 f231 f232 f233 f234 f235 f236 f237 f238
    f239 f240 f241 f242 f243 f244 f245 f246 f247 f248 f249 f250 f251 f252 f253 f254 f255 f256
    f257 f258 f259 f260 f261 f262 f263 f264 f265 f266 f267 f268 f269 f270 f271 f272 f273 f274
    f275 f276 f277 f278 f279 f280 f281 f282 f283 f284 f285 f286 f287 f288 f289 f290 f291 f292
    f293 f294 f295 f296 f297 f298 f299
);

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

/// 17,000 bytes a level, held behind pointers, that does not hold itself.
#[derive(FromJson)]
pub struct Level<T> {
    #[serde(skip)]
    pad: Pad,
    next: Option<Box<T>>,
}

pub struct Pad([u8; 16_992]);

impl Default for Pad {
    fn default() -> Self {
        Pad([0; 16_992])
    }
}

/// Thirteen optional arrays, 10,008 bytes a level, held in a `BTreeMap` and read over the
/// container's default: of the shapes measured, one whose levels take the most stack for their size.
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

type Eight = Level<Level<Level<Level<Level<Level<Level<Level<u8>>>>>>>>;
type Nine = Level<Eight>;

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
    eight: Eight,
    nine: Nine,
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

    #[route("/eight", post = crate::eight)]
    pub struct Eight;

    #[route("/nine", post = crate::nine)]
    pub struct Nine;
}

const REFUSED: &str = "a value nested more than 8 levels deep is read into at most 96 KiB of types";

/// `body` posted to `path` of the app on a thread with [`STACK`]: the status and the answer.
fn post(app: fn() -> App, path: &str, body: String) -> (u16, String) {
    let path = path.to_owned();
    let run = move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async move {
            let req = Request::post(path).header(header::HOST, "localhost").header(header::CONTENT_TYPE, "application/json");
            let res = app().dev(false).router().oneshot(req.body(Body::from(body)).unwrap()).await.unwrap();
            let status = res.status().as_u16();
            (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
        })
    };
    std::thread::Builder::new().stack_size(STACK).spawn(run).unwrap().join().unwrap()
}

/// `n` values inside one another.
fn nested(n: usize, open: &str, close: &str) -> String {
    open.repeat(n - 1) + "{}" + &close.repeat(n - 1)
}

const NEXT: (&str, &str) = ("{\"next\":", "}");
const NOT: (&str, &str) = ("{\"not\":", "}");
const KIDS: (&str, &str) = ("{\"kids\":{\"a\":", "}}");
const AND: (&str, &str) = ("{\"and\":[", "]}");

#[test]
fn a_body_whose_type_holds_itself_is_read_or_refused_on_a_workers_stack() {
    let routes: fn() -> App = || App::new(url::router());
    let fits = |size: usize| 96 * 1024 / size;
    let (w120, w300, filter) = (fits(size_of::<Hand120>()), fits(size_of::<Hand300>()), fits(size_of::<HandFilter>()));
    assert_eq!((w120, w300, filter), (34, 13, 25), "the levels docs/design.md#limit-form-nesting gives");
    assert_eq!(size_of::<Derived300>(), size_of::<Hand300>());
    for (path, (open, close), deepest, most) in [
        ("/derived-120", NEXT, w120, 127),
        ("/hand-120", NEXT, w120, 127),
        ("/derived-300", NEXT, w300, 127),
        ("/hand-300", NEXT, w300, 127),
        ("/derived-filter", NOT, filter, 127),
        ("/hand-filter", NOT, filter, 127),
        ("/mapped", KIDS, fits(size_of::<Mapped>()), 63),
        // An object and an array a level.
        ("/derived-filter", AND, filter, 64),
        ("/hand-filter", AND, filter, 64),
    ] {
        let (status, text) = post(routes, path, nested(deepest, open, close));
        assert_eq!((status, text.as_str()), (200, "read"), "{path}: {deepest} levels");
        for levels in [deepest + 1, most] {
            let (status, text) = post(routes, path, nested(levels, open, close));
            assert_eq!(status, 400, "{path}: {levels} levels: {text}");
            assert!(text.contains(REFUSED), "{path}: {levels} levels: {text}");
        }
    }
}

/// Eight levels are read whatever they weigh, so a type that does not hold itself reads as before.
#[test]
fn eight_levels_past_the_size_are_read() {
    assert!(8 * size_of::<Eight>() > 96 * 1024);
    let routes: fn() -> App = || App::new(url::router());
    assert_eq!(post(routes, "/eight", nested(8, NEXT.0, NEXT.1)), (200, "read".to_owned()));
    let (status, text) = post(routes, "/nine", nested(9, NEXT.0, NEXT.1));
    assert_eq!(status, 400, "{text}");
    assert!(text.contains(REFUSED), "{text}");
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
        for (tool, (open, close), deepest) in [("wide", NEXT, 34), ("filter", NOT, 25)] {
            // 120 levels: the message is itself read at most 127 levels deep.
            for (levels, reads) in [(deepest, true), (deepest + 1, false), (120, false)] {
                let input = nested(levels, open, close);
                let message = format!(
                    r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{input}}}}}"#
                );
                let (status, text) = post(app, "/mcp", message);
                assert_eq!(status, 200, "{tool}: {levels} levels: {text}");
                assert_eq!(text.contains(r#""ok":true"#), reads, "{tool}: {levels} levels: {text}");
                assert_eq!(text.contains(REFUSED), !reads, "{tool}: {levels} levels: {text}");
            }
        }
    }
}
