//! Compile errors in Corten's words, checked by building a small app against this crate:
//!
//! 1. A handler a route names that takes an argument no request can fill fails at the handler's
//!    name in `#[route(..)]` and names the argument: before, the error was that axum's `Handler`
//!    is not implemented, with a hint to use `#[axum::debug_handler]`, and named no argument (#761).
//! 2. A value that is not a link where an `Href` is expected says what a link is (#974).
//! 3. An `Option` of a type that is only `Display` in an attribute says what an `Option` takes
//!    there (#1111).
//! 4. A wrong argument deep in a long handler call is refused in Corten's words, at the argument,
//!    and no error is about the private trait that holds the arguments (#1100).
//! 5. A part read again from a route whose handler may answer its page, and a route that says
//!    `patches` whose `get` handler may, are refused in Corten's words, the second at the
//!    handler's name (#1342).
//! 6. `patches` on a route with no `get`, on an `unstaged` route or on a route with a type
//!    parameter is refused with a message that says which (#1342).
//! 7. A route that says `patches` mounted by hand with a `get` that may answer its page is
//!    refused when the app builds, with a message that says what to give it (#1342).
//! 8. `data` on a route with no `get`, on an `unstaged` route or on a route with a type
//!    parameter, `data` named twice or naming no type, and `data` with `rows` are each refused with
//!    a message that says which (#1399).
//! 9. `FromJson` names the conflicting serde attributes, or tells how to write a malformed
//!    conversion attribute.
//! 10. `tool(get)` where it can name no tool, or twice, or as the route's other tool, and a word
//!     `tool(..)` does not take, are each refused at the word with a message that says why (#3632).
//! 11. Every class that is not in a component's stylesheet is refused at its place, and the rest of
//!     the markup is checked in the same build.
//! 12. A list the server draws empty, for a script that takes its rows, is told to keep its loop, at
//!     the ref or at the handler call.
//! 13. A handler named through `Self` is refused at that word, for a method and for an action.
//! 14. A handler that takes `RelayRequest` and answers for itself is told what such a handler
//!     answers, and one that takes it before its last argument, or on a route without a stage, is
//!     refused.
//! 15. `standalone` on a module that is no API's, twice or with a value, and a handler of a
//!     `standalone` module that takes or answers what only an app has, are each refused with a
//!     message that says what to write (#3047).
//!
//! Each app is built with `cargo`, offline, from the workspace's lock, in the target directory
//! `link_clash` builds in, so they share the dependencies' builds.

use std::{path::Path, process::Command};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The errors `cargo build` prints for an app whose `home` takes `args`.
fn build(args: &str) -> (bool, String) {
    build_main("handler-message", &format!("use corten::prelude::*;\n\n#[corten::routes]\nmod url {{\n    #[route(\"/\", get = home)]\n    pub struct Home;\n}}\n\npub struct Name;\n\n#[allow(unused_variables)]\nasync fn home({args}) -> HtmlResult {{\n    req.redirect(&url::Home)\n}}\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"))
}

/// The errors `cargo build` prints for an app in `dir`, a package of that name (so two tests
/// building at once in one target directory do not write each other's binary), whose `main.rs` is
/// `main`.
fn build_main(dir: &str, main: &str) -> (bool, String) {
    build_main_with(dir, main, &[])
}

/// `build_main` with Corten's `features` on.
fn build_main_with(dir: &str, main: &str, features: &[&str]) -> (bool, String) {
    let corten = Path::new(env!("CARGO_MANIFEST_DIR")).to_string_lossy().replace('\\', "/");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(dir);
    let features = features.iter().map(|feature| format!("\"{feature}\"")).collect::<Vec<_>>().join(", ");
    write(
        &root.join("Cargo.toml"),
        &format!("[package]\nname = \"{dir}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\ncorten = {{ package = \"corten-run\", path = \"{corten}\", features = [{features}] }}\n\n[workspace]\n"),
    );
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"), root.join("Cargo.lock")).unwrap();
    write(&root.join("src/main.rs"), main);
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("link-clash-target");
    let out = Command::new(env!("CARGO"))
        .args(["build", "--offline", "-q"])
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn a_handler_argument_no_request_fills_is_named_in_cortens_words() {
    // Before the last argument (read from the head) and as the last (which may read the body).
    for args in ["name: Name, req: Req", "req: Req, name: Name"] {
        let (ok, stderr) = build(args);
        assert!(!ok, "a handler taking ({args}) compiled");
        assert!(stderr.contains("cannot serve this route"), "Corten's message for ({args}): {stderr}");
        // The second error names the argument, in Corten's words (the trait's own
        // `on_unimplemented`), and the trait it lacks is Corten's: its note is the trait's own, and
        // with no other trait of that name in the build rustc names it without its path.
        assert!(stderr.contains("a request cannot fill `Name`"), "the argument named for ({args}): {stderr}");
        assert!(stderr.contains("`FromRequestParts<()>` is not implemented for `Name`"), "the trait for ({args}): {stderr}");
        assert!(stderr.contains("implements corten::extract::FromRequestParts"), "Corten's trait's note for ({args}): {stderr}");
        assert!(!stderr.contains("debug_handler"), "no axum hint for ({args}): {stderr}");
    }
    let (ok, stderr) = build("req: Req");
    assert!(ok, "the same app with a handler a request can call: {stderr}");
}

/// A value that is not a link where one is expected says what a link is, and that a boxed route is
/// not one, where before rustc's list of the types that are ended in "and 120 others" (#974).
#[test]
fn a_value_that_is_not_a_link_says_what_a_link_is() {
    let app = |link: &str| {
        format!("use corten::{{prelude::*, Href}};\n\n#[derive(Route)]\n#[route(\"/pull-sheet\")]\nstruct PullSheet;\n\nfn go(_: &dyn Href) {{}}\n\nfn main() {{\n    go(&{link});\n}}\n")
    };
    let (ok, stderr) = build_main("href-message", &app("Box::new(PullSheet)"));
    assert!(!ok, "a boxed route compiled as a link");
    assert!(stderr.contains("`Box<PullSheet>` is not a link"), "Corten's message: {stderr}");
    assert!(stderr.contains("a link is a `#[derive(Route)]` value"), "the note on what a link is: {stderr}");
    assert!(stderr.contains("boxed as `Box<dyn Href>`"), "the note on a boxed route: {stderr}");
    assert!(!stderr.contains(" others"), "no list of every type that is a link: {stderr}");
    let (ok, stderr) = build_main("href-message", &app("\"/pull-sheet\""));
    assert!(!ok, "text compiled as a link");
    assert!(stderr.contains("`Local::parse(text)`"), "the way from text to a link: {stderr}");
    let (ok, stderr) = build_main("href-message", &app("(Box::new(PullSheet) as Box<dyn Href>)"));
    assert!(ok, "the same link boxed as Box<dyn Href>: {stderr}");
}

/// An `Option` of a type that is only `Display` cannot be an attribute's value (`Option<T>` needs
/// `T: AttrValue`), and the error says what it takes; an `Option` of a `UrlValue` enum compiles.
#[test]
fn an_option_in_an_attribute_says_what_it_takes() {
    let app = |value: &str| {
        format!("use corten::prelude::*;\n\nstruct Shown;\n\nimpl std::fmt::Display for Shown {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        f.write_str(\"shown\")\n    }}\n}}\n\n#[derive(Clone, Copy, UrlValue)]\nenum Finish {{\n    Weathered,\n}}\n\nfn main() {{\n    let _ = (Shown, Finish::Weathered);\n    let _ = html! {{ <div data-a={{{value}}}></div> }}.to_html();\n}}\n")
    };
    let (ok, stderr) = build_main("attr-message", &app("Some(Shown)"));
    assert!(!ok, "an Option of a Display type compiled as an attribute");
    assert!(stderr.contains("this value cannot be written in an attribute"), "Corten's message: {stderr}");
    assert!(stderr.contains("if the value is an `Option`"), "the note on an Option: {stderr}");
    let (ok, stderr) = build_main("attr-message", &app("Some(Finish::Weathered)"));
    assert!(ok, "an Option of a UrlValue enum: {stderr}");
}

/// A number for the fourteenth of a handler's sixteen parameters is refused at the number, in
/// Corten's words, as a wrong first argument is; no error's headline names the private `Args`
/// that holds the arguments (nor `Both`, which holds them past twelve), as the twelve-argument
/// ceiling's did (#1100).
#[test]
fn a_wrong_argument_in_a_long_call_is_refused_at_the_argument() {
    let script = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mixer.js")).unwrap();
    write(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("args-message/src/mixer.js"), &script);
    let app = |fourteenth: &str| {
        format!(
            "use corten::prelude::*;\n\n#[component(js)]\nfn Mixer() -> impl Render {{\n    let (a, b, c, d, e, f, g, h) = refs();\n    html! {{\n        <div on:connect={{js::start(a, b, c, d, e, f, g, h, \"i\", \"j\", \"k\", \"l\", \"m\", {fourteenth}, \"o\", signal)}}>\n            <canvas ref={{a}}></canvas><p ref={{b}}></p><p ref={{c}}></p><button ref={{d}}></button>\n            <input ref={{e}}><select ref={{f}}></select><output ref={{g}}></output><button ref={{h}}></button>\n        </div>\n    }}\n}}\n\nfn main() {{\n    let _ = Mixer {{}}.to_html();\n}}\n"
        )
    };
    let (ok, stderr) = build_main("args-message", &app("42"));
    assert!(!ok, "a number for a string parameter compiled");
    assert!(stderr.contains("this argument does not match the handler's JSDoc type"), "Corten's message: {stderr}");
    // The number's line and column: the call is on line 7, and `42` starts at column 85. rustc
    // writes the path with the platform's separator.
    assert!(
        stderr.contains("src/main.rs:7:85") || stderr.contains("src\\main.rs:7:85"),
        "the error points at the argument: {stderr}"
    );
    for line in stderr.lines().filter(|l| l.starts_with("error")) {
        for private in ["Args", "Both", "Bind", "__private"] {
            assert!(!line.contains(private), "an error's headline names {private}: {line}\n{stderr}");
        }
    }
    let (ok, stderr) = build_main("args-message", &app("\"n\""));
    assert!(ok, "the same call with a string there: {stderr}");
}

/// `ReadAgain::from` of a route that does not say `patches`, and a `patches` route whose `get`
/// handler returns a plain `HtmlResult`, each say what is missing; the second points at the
/// handler's name in `#[route(..)]` (#1342).
#[test]
fn a_part_read_again_from_a_route_that_may_answer_its_page_says_why() {
    let app = |patches: bool, answer: &str| {
        let patches = if patches { ", patches" } else { " " };
        format!(
            "use std::time::Duration;\nuse corten::prelude::*;\n\n#[corten::routes]\nmod url {{\n    #[route(\"/alerts\", get = alerts{patches})]\n    pub struct Alerts;\n}}\n\n#[derive(Id)]\nstruct ListId;\n\nasync fn alerts(req: Req) -> {answer} {{\n    let again = ReadAgain {{ after: Duration::from_secs(1) }}.from(url::Alerts);\n    req.action().ok_or_else(corten::Error::not_found)?.patch(html! {{ <ul id={{ListId}}></ul> {{again}} }})\n}}\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"
        )
    };
    let (ok, stderr) = build_main("patches-message", &app(false, "HtmlResult"));
    assert!(!ok, "ReadAgain::from of a route that does not say patches compiled");
    assert!(stderr.contains("is not a route `ReadAgain::from` can read"), "Corten's message: {stderr}");
    assert!(stderr.contains("say `patches` on the route"), "the note on what to do: {stderr}");
    let (ok, stderr) = build_main("patches-message", &app(true, "HtmlResult"));
    assert!(!ok, "a patches route whose get handler returns HtmlResult compiled");
    assert!(
        stderr.contains("the route says `patches`, and its get handler's answer may answer the runtime's read with a page or a redirect (its kind is `AnyAnswer`, not `Patches`)"),
        "Corten's message: {stderr}"
    );
    // `alerts` in `get = alerts` on line 6, at column 30.
    assert!(
        stderr.contains("src/main.rs:6:30") || stderr.contains("src\\main.rs:6:30"),
        "the error points at the handler's name: {stderr}"
    );
    let (ok, stderr) = build_main("patches-message", &app(true, "HtmlResult<Patches>"));
    assert!(ok, "the same app with HtmlResult<Patches>: {stderr}");
}

/// A `patches` route mounted by hand (`Area::route`) with a `get` handler that returns a plain
/// `HtmlResult`, or with no `get` at all, stops the build and says what it takes; with
/// `HtmlResult<Patches>` it builds (#1342).
#[test]
fn a_patches_route_mounted_by_hand_with_a_page_handler_says_why() {
    let app = |answer: &str, method: &str| {
        format!(
            "use corten::prelude::*;\n\n#[derive(Route)]\n#[route(\"/admin\")]\nstruct Admin;\n\n#[corten::routes]\nmod url {{\n    #[route(\"/admin/alerts\", get = alerts, patches)]\n    pub struct Alerts;\n}}\n\n#[derive(Id)]\nstruct ListId;\n\nasync fn alerts(req: Req) -> HtmlResult<Patches> {{\n    req.action().ok_or_else(corten::Error::not_found)?.patch(html! {{ <ul id={{ListId}}></ul> }})\n}}\n\nasync fn mounted(req: Req) -> {answer} {{\n    req.action().ok_or_else(corten::Error::not_found)?.patch(html! {{ <ul id={{ListId}}></ul> }})\n}}\n\nfn main() {{\n    let _ = alerts;\n    let _ = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Alerts>({method}(mounted))).router();\n}}\n"
        )
    };
    for (answer, method) in [("HtmlResult", "get"), ("HtmlResult<Patches>", "post")] {
        let (ok, stderr) = build_main("patches-mount-message", &app(answer, method));
        assert!(!ok, "a patches route mounted with {method}({answer}) built");
        assert!(stderr.contains("error[E0080]"), "an error when the app builds: {stderr}");
        assert!(
            stderr.contains("says `patches`, and the handlers it is mounted with have no get that answers a patch"),
            "Corten's message: {stderr}"
        );
        assert!(stderr.contains("mounted_with::<Alerts"), "the route named: {stderr}");
    }
    let (ok, stderr) = build_main("patches-mount-message", &app("HtmlResult<Patches>", "get"));
    assert!(ok, "the same mount with HtmlResult<Patches>: {stderr}");
}

/// A `data` route mounted by hand (`Area::route`, `Api::route`) with a `get` handler that
/// answers a page, a screen of other data, or with no `get` at all, does not compile and says what
/// it takes, at the mount; with a screen of its data it builds. Code generic over the route it
/// mounts at is told the bound that lets it (#1399).
#[test]
fn a_data_route_mounted_by_hand_with_a_page_handler_says_why() {
    let app = |answer: &str, body: &str, main: &str| {
        format!(
            "use corten::prelude::*;\n\n#[derive(Route)]\n#[route(\"/admin\")]\nstruct Admin;\n\n#[derive(ToJson)]\npub struct Listing {{\n    name: String,\n}}\n\n#[derive(ToJson)]\npub struct Order {{\n    id: u32,\n}}\n\n#[corten::routes]\nmod url {{\n    #[route(\"/admin/sets\", get = sets, data = Listing)]\n    pub struct Sets;\n}}\n\nfn doc() -> impl Document {{\n    html! {{ <html><head><title>\"Sets\"</title><Corten /></head><body><main>\"Sets\"</main></body></html> }}\n}}\n\nasync fn sets(req: Req) -> HtmlResult<corten::Screen<Listing>> {{\n    req.screen(&Listing {{ name: \"All\".into() }}, doc())\n}}\n\n#[allow(dead_code)]\nasync fn mounted(req: Req) -> {answer} {{\n    {body}\n}}\n\n{main}\n"
        )
    };
    let area = |method: &str| {
        format!("fn main() {{\n    let _ = sets;\n    let _ = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Sets>({method}(mounted))).router();\n}}")
    };
    let api = "fn main() {\n    let _ = sets;\n    let _ = App::new(Routes::new()).api::<Admin>(|api| api.route::<url::Sets>(get(mounted)));\n}".to_string();
    let generic = |bound: &str| {
        format!("fn mount<R: {bound}>(admin: Area<Admin>, methods: corten::Methods) -> Area<Admin> {{\n    admin.route::<R>(methods)\n}}\n\nfn main() {{\n    let _ = (sets, url::Sets, mount::<Admin>);\n}}")
    };
    let page = ("HtmlResult", "req.page(doc())");
    let other = ("HtmlResult<corten::Screen<Order>>", "req.screen(&Order { id: 7 }, doc())");
    let mine = ("HtmlResult<corten::Screen<Listing>>", "req.screen(&Listing { name: \"Mine\".into() }, doc())");
    for ((answer, body), main, kind, at) in [
        (page, area("get"), "AnyAnswer", "admin.route::<url::Sets>"),
        (other, area("get"), "Screen<Order>", "admin.route::<url::Sets>"),
        // No get at all: a post that answers the right data still cannot answer a read.
        (mine, area("post"), "AnyAnswer", "admin.route::<url::Sets>"),
        (page, api.clone(), "AnyAnswer", "api.route::<url::Sets>"),
        (page, generic("corten::Route"), "AnyAnswer", "admin.route::<R>"),
    ] {
        let (ok, stderr) = build_main_with("data-mount-message", &app(answer, body, &main), &["json"]);
        assert!(!ok, "a data route mounted at {at} with {answer} built");
        assert!(stderr.contains("error[E0277]"), "an error when the crate compiles: {stderr}");
        assert!(stderr.contains("the handlers mounted here may not serve the route, which names"), "Corten's message: {stderr}");
        // The kind as rustc names it, with or without its path (`corten::answer::AnyAnswer`).
        assert!(
            stderr.contains(&format!("{kind}`: no get, or a get that may answer a page, a redirect or other data)")),
            "the kind its handlers answer as: {stderr}"
        );
        assert!(stderr.contains("R: corten::Route<Data = corten::route::NoData>"), "the bound for generic code: {stderr}");
        assert!(stderr.contains(at), "the error points at the mount: {stderr}");
    }
    for main in [area("get"), api, generic("corten::Route<Data = corten::route::NoData>")] {
        let (ok, stderr) = build_main_with("data-mount-message", &app(mine.0, mine.1, &main), &["json"]);
        assert!(ok, "the mount with a screen of its data, or bounded to a route without data: {main}: {stderr}");
    }
}

/// `patches` where it cannot hold: a route with no `get`, an `unstaged` one, one with a type
/// parameter, one that says `data` too. Each is refused by the routes module with its own reason, which the `compile_fail`
/// doctests on `corten::routes` cannot tell apart (#1342).
#[test]
fn patches_where_no_get_handler_can_answer_a_patch_says_why() {
    let app = |route: &str, handler: &str| {
        format!(
            "use corten::prelude::*;\n\n#[corten::routes]\nmod url {{\n    {route}\n}}\n\n#[allow(unused_variables)]\n{handler}\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"
        )
    };
    let patch = "async fn alerts(req: Req) -> HtmlResult<Patches> {\n    req.action().ok_or_else(corten::Error::not_found)?.patch(html! {})\n}";
    for (route, handler, said) in [
        (
            "#[route(\"/alerts\", post = alerts, patches)]\n    pub struct Alerts;",
            patch,
            "patches says what Alerts's get answers when the runtime reads it, and it has no get",
        ),
        (
            "#[route(\"/alerts\", get = alerts, unstaged, patches)]\n    pub struct Alerts;",
            "async fn alerts() -> &'static str {\n    \"alerts\"\n}",
            "unstaged serves Alerts with a handler that takes no Req, so it cannot answer a patch",
        ),
        (
            "#[route(\"/alerts\", get = alerts, patches)]\n    pub struct Alerts<T> {\n        pub after: Option<T>,\n    }",
            patch,
            "Alerts has a type parameter, so it cannot say patches",
        ),
        (
            "#[route(\"/alerts\", get = alerts, data = Alerted, patches)]\n    pub struct Alerts;",
            patch,
            "a route is one or the other, so say data or patches, not both",
        ),
    ] {
        let (ok, stderr) = build_main("patches-where-message", &app(route, handler));
        assert!(!ok, "{route} compiled");
        assert!(stderr.contains(said), "the reason for {route}: {stderr}");
    }
}

/// `data` where it cannot hold: a route with no `get`, an `unstaged` one, one with a type
/// parameter, `data` named twice or naming no type, and `data` with `rows`. Each is refused by
/// the routes module with its own reason, which the `compile_fail` doctests on `corten::routes`
/// cannot tell apart (#1399).
#[test]
fn data_where_no_get_handler_can_answer_it_says_why() {
    let app = |route: &str| {
        format!(
            "use corten::prelude::*;\n\n#[corten::routes]\nmod url {{\n    {route}\n}}\n\npub struct Listing;\npub struct Row;\n\nasync fn set() -> &'static str {{\n    \"set\"\n}}\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"
        )
    };
    for (route, said) in [
        (
            "#[route(\"/sets\", post = set, data = Listing)]\n    pub struct Set;",
            "data names what Set's get answers a data client with",
        ),
        (
            "#[route(\"/sets\", get = set, unstaged, data = Listing)]\n    pub struct Set;",
            "unstaged serves Set with a handler that takes no Req, so it cannot answer a screen's data",
        ),
        (
            "#[route(\"/sets\", get = set, data = Listing)]\n    pub struct Set<T> {\n        pub after: Option<T>,\n    }",
            "Set has a type parameter, so it cannot name its data",
        ),
        ("#[route(\"/sets\", get = set, data = Listing, data = Listing)]\n    pub struct Set;", "data is named twice"),
        ("#[route(\"/sets\", get = set, data = 3)]\n    pub struct Set;", "data names the screen's data type"),
        (
            "#[route(\"/sets\", get = set, rows = Row, data = Listing)]\n    pub struct Set;",
            "a route is one or the other, so say data or rows, not both",
        ),
    ] {
        let (ok, stderr) = build_main("data-where-message", &app(route));
        assert!(!ok, "{route} compiled");
        assert!(stderr.contains(said), "the reason for {route}: {stderr}");
    }
}

/// `Self` as a handler's first segment, refused at the word (`^` before it here): the macro writes
/// the path in an `impl` of its own, where rustc's error named the macro's type.
#[test]
fn a_handler_named_through_self_says_to_name_its_type() {
    for (route, key) in [
        ("#[route(\"/\", get = ^Self::show)]", "get"),
        ("#[route(\"/\", get = Shop::show, post(sku) = ^Self::set)]", "post(sku)"),
    ] {
        let line = format!("    {route}");
        let column = line.find('^').expect("the word the error points at") + 1;
        let above = "use corten::prelude::*;\n\n#[corten::routes]\nmod url {\n    use super::Shop;\n\n";
        let main = format!(
            "{above}{}\n    pub struct Home;\n}}\n\npub struct Shop;\n\nimpl Shop {{\n    async fn show(req: Req) -> HtmlResult {{\n        req.redirect(&url::Home)\n    }}\n    async fn set(req: Req) -> HtmlResult {{\n        req.redirect(&url::Home)\n    }}\n}}\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n",
            line.replace('^', "")
        );
        let said = format!("error: a module of routes has no Self, even inside an impl's function: name the handler's type itself, {key} = Shop::show");
        let place = format!("--> src/main.rs:{}:{column}", above.lines().count() + 1);
        let (ok, stderr) = build_main("self-handler-message", &main);
        assert!(!ok, "{route} compiled");
        let lines: Vec<String> = stderr.lines().map(|line| line.trim_start().replace('\\', "/")).collect();
        assert!(lines.windows(2).any(|pair| pair[0] == said && pair[1] == place), "{route}: {said} {place}: {stderr}");
    }
}

/// `tool(get)` where it cannot name a tool, each refused with its own reason at the word that is
/// wrong (`^` before it here), which `compile_fail` doctests cannot tell apart (#3632). Every case is
/// a module of one app, since the macro reports each module's own error.
#[test]
fn a_read_tool_that_cannot_be_one_says_why() {
    let both = "get = read, post = write";
    let words = "tool(..) takes one word: get, for the tool of a get beside a write (always idempotent), or idempotent, for a write that a repeated call leaves as one call would; a write's tool is otherwise tool = \"name\"";
    let cases = [
        (
            "post = write, ^tool(get) = \"a\", tool_output(get) = Read".to_owned(),
            "tool(get) names the tool of the route's get, and this route has no get: a write's tool is tool = \"name\"",
        ),
        (
            "get = read, ^tool(get) = \"a\", tool_output(get) = Read".to_owned(),
            "this get has no post, put, patch or delete beside it, so its tool is tool = \"name\": tool(get) is for a get beside a write",
        ),
        (
            format!("{both}, tool = \"a\", tool_output = Read, ^tool(get) = \"a\", tool_output(get) = Read"),
            "tool(get) and tool are both named \"a\": give each tool its own name",
        ),
        (
            format!("{both}, tool(get) = \"a\", ^tool(get) = \"b\", tool_output(get) = Read"),
            "tool(get) is named twice",
        ),
        (format!("{both}, tool(get, ^idempotent) = \"a\", tool_output(get) = Read"), words),
        (format!("{both}, tool(^post) = \"a\", tool_output = Read"), words),
        (format!("{both}, tool(get) = ^a, tool_output(get) = Read"), "tool(get)'s name is a string: tool(get) = \"items.get\""),
        (
            format!("{both}, ^tool(get) = \"a\", tool_output = Read"),
            "a get route tool names its output: data = T, or tool_output(get) = T",
        ),
        (
            format!("{both}, tool = \"a\", tool_output = Read, tool_output(get) = ^Read"),
            "tool_output(get) belongs to a route with tool(get) = \"name\"",
        ),
        (
            format!("{both}, tool = \"a\", tool_output(^post) = Read"),
            "tool_output(..) takes only get, for the tool that tool(get) names; the route's own is tool_output = ..",
        ),
        (
            "get = read, unstaged, ^tool(get) = \"a\", tool_output(get) = Read".to_owned(),
            "an unstaged route cannot be a tool: its handler reads no caller and no body, which a tool's call sends",
        ),
        (
            "get = read, post = write, put = write, ^tool = \"a\", tool_output = Read".to_owned(),
            "a route tool calls one handler, and this route has several writes: split it. Beside several writes only a get is a tool, tool(get) = \"name\"",
        ),
    ];
    let mut main = String::from("fn main() {}\n");
    let mut expected = Vec::new();
    for (at, (route, said)) in cases.iter().enumerate() {
        main.push_str(&format!("#[corten::routes]\nmod case_{at} {{\n"));
        let line = format!("    #[route(\"/{at}\", {route})]");
        let column = line.find('^').expect("the word an error points at") + 1;
        expected.push((route, format!("error: {said}"), format!("--> src/main.rs:{}:{column}", main.lines().count() + 1)));
        main.push_str(&format!("{}\n    pub struct Case;\n}}\n", line.replace('^', "")));
    }
    let (ok, stderr) = build_main_with("tool-get-message", &main, &["agent"]);
    assert!(!ok, "tools that cannot be compiled");
    let lines: Vec<String> = stderr.lines().map(|line| line.trim_start().replace('\\', "/")).collect();
    for (route, said, place) in &expected {
        assert!(lines.windows(2).any(|pair| pair[0] == *said && pair[1] == *place), "{route}: {said} {place}: {stderr}");
    }

    // The read's output is held to the `get`'s answer, whatever the write's is.
    let app = |output: &str| {
        format!(
            "use corten::prelude::*;\n\n#[derive(ToJson)]\npub struct Found {{ n: u32 }}\n#[derive(ToJson)]\npub struct Made {{ n: u32 }}\n\nasync fn read() -> JsonResult<Found> {{\n    Ok(Json(Found {{ n: 1 }}))\n}}\nasync fn write() -> JsonResult<Made> {{\n    Ok(Json(Made {{ n: 1 }}))\n}}\n\n#[corten::routes]\nmod url {{\n    #[route(\"/\", get = read, post = write, tool(get) = \"find\", tool_output(get) = {output}, tool = \"make\", tool_output = Made)]\n    pub struct Home;\n}}\n\nfn main() {{\n    let _ = corten::agent::Tools::<()>::new(\"a\", \"1\").from_route::<url::Home>();\n}}\n"
        )
    };
    let (ok, stderr) = build_main_with("tool-get-message", &app("Made"), &["agent"]);
    assert!(!ok, "a read tool whose output is the write's compiled");
    assert!(stderr.contains("a route tool whose output is `Made` cannot answer"), "Corten's message: {stderr}");
    let (ok, stderr) = build_main_with("tool-get-message", &app("Found"), &["agent"]);
    assert!(ok, "the same route with the read's own output: {stderr}");
}

#[test]
fn from_json_says_why_serde_container_attributes_are_refused() {
    let (ok, stderr) = build_main_with(
        "from-json-message",
        r#"
#[derive(corten::FromJson)]
#[serde(transparent)]
enum Marker { Present }

#[derive(corten::FromJson)]
#[serde(transparent, into = "u64")]
struct TransparentInto(u64);

#[derive(corten::FromJson)]
#[serde(from = "u64")]
#[serde(transparent)]
struct TransparentFrom(u64);

#[derive(corten::FromJson)]
#[serde(transparent, try_from = "u64")]
struct TransparentTryFrom(u64);

#[derive(corten::FromJson)]
#[serde(try_from = "u64", from = "u64")]
struct TwoConversions(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into)]
struct MalformedInto(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into = "u64" + "u8")]
struct TrailingInto(u64);

#[derive(corten::FromJson)]
#[serde(from = "u64", try_from = "u64" + "u8")]
struct TrailingTryFrom(u64);

#[derive(corten::FromJson)]
#[serde(transparent, from = 42)]
struct NumberFrom(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into =)]
struct MissingInto(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into = "u64"junk)]
struct SuffixedInto(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into = r"u64"raw_junk)]
struct RawSuffixedInto(u64);

#[derive(corten::FromJson)]
#[serde(transparent, into = "u64" unrelated)]
struct UnseparatedInto(u64);

fn main() {}
"#,
        &["json"],
    );
    assert!(!ok, "incompatible serde attributes compiled");
    for said in [
        r#"#[serde(transparent)] is not allowed on an enum"#,
        r#"#[serde(transparent)] is not allowed with #[serde(into = "...")]"#,
        r#"#[serde(transparent)] is not allowed with #[serde(from = "...")]"#,
        r#"#[serde(transparent)] is not allowed with #[serde(try_from = "...")]"#,
        r#"#[serde(from = "...")] and #[serde(try_from = "...")] conflict with each other"#,
        r#"FromJson: use #[serde(into = "...")]"#,
        r#"expected serde into attribute to be a string: `into = "..."`"#,
        r#"expected serde try_from attribute to be a string: `try_from = "..."`"#,
        r#"expected serde from attribute to be a string: `from = "..."`"#,
        "unexpected end of input, expected an expression",
        "unexpected suffix `junk` on string literal",
        "unexpected suffix `raw_junk` on string literal",
        "expected `,`",
    ] {
        let expected = format!("error: {said}");
        assert!(stderr.lines().any(|line| line == expected), "missing {expected}: {stderr}");
    }
}

#[test]
fn json_derives_accept_serde_attributes_with_empty_macro_visibility() {
    let (ok, stderr) = build_main_with(
        "json-macro-visibility",
        r#"
macro_rules! shapes {
    ($vis:vis $name:ident) => {
        #[derive(corten::ToJson, corten::FromJson)]
        $vis struct $name {
            #[serde(rename = "wire" $vis)]
            value: u64,
        }

        #[derive(corten::FromJson)]
        #[serde(bound(deserialize = "") $vis)]
        $vis struct Bounded(u64);
    };
}

shapes!(Renamed);

fn main() {
    let renamed = corten::json::from_str::<Renamed>("{\"wire\":42}").unwrap();
    assert_eq!(corten::json::ToJson::to_json(&renamed), "{\"wire\":42}");
    assert_eq!(corten::json::from_str::<Bounded>("42").unwrap().0, 42);
}
"#,
        &["json"],
    );
    assert!(ok, "empty macro visibility should not change a serde attribute: {stderr}");
}

/// Every class a component's stylesheet does not have is refused at its own place, one written as
/// text too, and the build still checks the rest of the markup: an unknown name and a wrong type.
#[test]
fn every_wrong_class_is_reported_with_the_rest_of_the_markup() {
    write(
        &Path::new(env!("CARGO_TARGET_TMPDIR")).join("class-message/src/board_page.css"),
        ".top { gap: 6px }\n.search { gap: 6px }\n",
    );
    let app = |[page, side, search, name, level]: [&str; 5]| {
        format!(
            r#"use corten::prelude::*;

#[component]
fn Title<'a>(text: &'a str, level: u32) -> impl Render {{
    html! {{ <h1 data-level={{level}}>{{text}}</h1> }}
}}

#[component(css)]
fn BoardPage<'a>(name: &'a str) -> impl Render {{
    html! {{
        <main class={{{page}}}>
            <header class={{[Top, {side}]}}><Title text={{{name}}} level={{{level}}} /></header>
            <p class={{{search}}}></p>
        </main>
    }}
}}

fn main() {{
    let _ = BoardPage {{ name: "x" }}.to_html();
}}
"#
        )
    };
    let (ok, stderr) = build_main("class-message", &app(["Page", "Side", "\"search\"", "nmae", "\"two\""]));
    assert!(!ok, "classes that are not in the stylesheet compiled");
    for (said, at) in [
        ("board_page.css has no class Page; its classes are Top, Search", "11:22"),
        ("board_page.css has no class Side; its classes are Top, Search", "12:34"),
        ("\"search\" is a class of board_page.css", "13:23"),
        ("cannot find value `nmae`", "12:54"),
        ("mismatched types", "12:67"),
    ] {
        let mut lines = stderr.lines().skip_while(|line| !line.starts_with("error") || !line.contains(said));
        assert!(lines.next().is_some(), "missing {said}: {stderr}");
        assert!(lines.next().is_some_and(|line| line.trim_end().ends_with(at)), "{said} is not at {at}: {stderr}");
    }
    let (ok, stderr) = build_main("class-message", &app(["Top", "Search", "Search", "name", "2"]));
    assert!(ok, "the same markup with the stylesheet's classes: {stderr}");
}

/// A list the server draws empty, without the loop that says whose rows it holds, is refused at its
/// `ref={..}`, or at the handler call when that comes after it, never at the whole `html!`, and the
/// error says what to write; with the loop it builds.
#[test]
fn an_empty_list_a_script_fills_is_told_to_keep_its_loop() {
    let script = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/order_list.js")).unwrap();
    write(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("rows-message/src/order_list.js"), &script);
    let app = |head: &str, rows: &str, foot: &str| {
        format!(
            r#"use corten::prelude::*;

#[component(view)]
fn OrderRow(id: u32) -> impl Render {{
    html! {{ <tr key={{id}}><td>{{id}}</td></tr> }}
}}

#[component(js)]
fn OrderList() -> impl Render {{
    let body = refs();
    html! {{
        <table>
            <thead{head}></thead>
            <tbody ref={{body}}>{rows}</tbody>
            <tfoot{foot}></tfoot>
        </table>
    }}
}}

fn main() {{
    let _ = (OrderList {{}}.to_html(), OrderRow {{ id: 1 }}.to_html());
}}
"#
        )
    };
    let (call, row) = (" on:click={js::clear(body)}", "for id in [0; 0] { <OrderRow id={id} /> }");
    for (head, foot, at) in [(call, "", "main.rs:14:25"), ("", call, "main.rs:15:40")] {
        let (ok, stderr) = build_main("rows-message", &app(head, "", foot));
        assert!(!ok, "a list with no rows compiled as an element that holds them");
        assert!(stderr.contains(at), "the error is not at {at}: {stderr}");
        assert!(!stderr.contains("main.rs:11:5"), "an error points at the whole markup: {stderr}");
        assert!(stderr.contains("for id in [0; 0] { <Row id={id} /> }"), "what to write: {stderr}");
        let (ok, stderr) = build_main("rows-message", &app(head, row, foot));
        assert!(ok, "the same list with its loop: {stderr}");
    }
}

/// A handler that takes `RelayRequest` compiles where its answer is another server's, and where it
/// answers anything else the error says what to answer, or to take `Request`.
#[test]
fn a_handler_that_takes_a_request_to_pass_on_and_answers_for_itself_says_why() {
    let app = |route: &str, args: &str, answer: &str| {
        format!(
            "use corten::{{prelude::*, NoStore, PageOr, Relay, RelayRequest}};\n\n#[corten::routes]\nmod url {{\n    #[route(\"/old\", {route})]\n    pub struct Old;\n}}\n\n#[allow(unused_variables)]\nasync fn old({args}) -> {answer} {{\n    todo!()\n}}\n\n#[allow(dead_code)]\ntype Used = (NoStore<Relay>, PageOr<Relay>);\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"
        )
    };
    let takes = "method: corten::http::Method, request: RelayRequest";
    for answer in ["Relay", "corten::Result<Relay>"] {
        let (ok, stderr) = build_main("relay-message", &app("any = old", takes, answer));
        assert!(ok, "{answer}: {stderr}");
    }
    for answer in ["String", "HtmlResult", "PageOr<Relay>", "NoStore<Relay>", "Public<Relay>", "corten::Result<Public<Relay>>"] {
        let (ok, stderr) = build_main("relay-message", &app("any = old", takes, answer));
        assert!(!ok, "a handler that takes RelayRequest and answers {answer} compiled");
        assert!(stderr.contains("`Relay` or a `Result` of one where it takes `RelayRequest`"), "{answer}: {stderr}");
    }
    for (route, args, message) in [
        ("any = old", "request: RelayRequest, method: corten::http::Method", "a request cannot fill `RelayRequest`"),
        ("any = old", "request: Option<RelayRequest>", "cannot serve this route"),
        ("get = old, unstaged", "request: RelayRequest", "its handler cannot take `RelayRequest`"),
        ("get = old, without(deadline, error_pages)", "request: RelayRequest", "its handler cannot take `RelayRequest`"),
        ("get = old, without(error_pages)", "request: RelayRequest", "its handler cannot take `RelayRequest`"),
        ("post = old, without(same_origin)", "request: RelayRequest", "its handler cannot take `RelayRequest`"),
    ] {
        let (ok, stderr) = build_main("relay-message", &app(route, args, "Relay"));
        assert!(!ok, "{route} ({args}) compiled");
        assert!(stderr.contains(message), "{route} ({args}): {stderr}");
    }
}

/// A route that says `unchecked_origin` where it cannot be is told why, and that the word is for a
/// server that makes the check itself, with the way out that keeps Corten's.
#[test]
fn a_relay_that_leaves_the_check_to_no_server_says_why() {
    let app = |module: &str, route: &str, args: &str| {
        format!(
            "use corten::{{prelude::*, http::{{HeaderMap, Method}}, Relay, RelayRequest}};\n\n#[corten::routes{module}]\nmod url {{\n    #[route(\"/old\", {route})]\n    pub struct Old;\n}}\n\n#[allow(unused_variables, unused_imports, dead_code)]\nasync fn old({args}) -> corten::Result<Relay> {{\n    todo!()\n}}\n\n#[allow(dead_code)]\ntype Used = (HeaderMap, Method);\n\nfn main() {{\n    let _ = App::new(url::router());\n}}\n"
        )
    };
    let word = "any = old, unchecked_origin";
    let (ok, stderr) = build_main("unchecked-message", &app("", word, "method: Method, request: RelayRequest"));
    assert!(ok, "{stderr}");
    let itself = "only where the server behind checks other sites' writes itself";
    let answers = "are another server's, passed on as they come";
    for (module, route, args, messages) in [
        ("", "post = old, unchecked_origin", "request: RelayRequest", ["goes with any = ..", itself]),
        ("", "any = old, without(unchecked_origin)", "request: RelayRequest", ["is no word of without(..)", itself]),
        (
            "",
            "relay = old",
            "request: RelayRequest",
            [
                "write any = pass_on, where Corten refuses other sites' writes",
                "the server behind the route must check them itself",
            ],
        ),
        (
            "(caller = Viewer)",
            word,
            "request: RelayRequest",
            ["learns nothing of who is asking", "or leave unchecked_origin out, and Corten checks"],
        ),
        (
            "",
            word,
            "headers: HeaderMap, request: RelayRequest",
            ["its handler cannot take `HeaderMap`", "leaves unchecked_origin out, and Corten refuses other sites' writes"],
        ),
        ("", word, "method: Method", ["this handler does not take one to pass on", "or leave unchecked_origin out"]),
        (
            "",
            "any = old, without(same_origin)",
            "request: RelayRequest",
            ["is for the one post = .. of a form on any site", "any = pass_on, unchecked_origin"],
        ),
        (
            "",
            "any = old, unchecked_origin = true",
            "request: RelayRequest",
            ["takes no value", "any = pass_on, unchecked_origin"],
        ),
        ("", "any = old, unchecked_origin, unchecked_origin", "request: RelayRequest", ["is named twice", "error"]),
        (
            "",
            "any = old, unchecked_origin, without(compression)",
            "request: RelayRequest",
            ["keeps every other stage", "leave without(..) out"],
        ),
        ("", "any = old, unchecked_origin, unstaged", "request: RelayRequest", ["keeps every other stage", "leave unstaged out"]),
        ("", "any = old, unchecked_origin, tool = \"old\"", "request: RelayRequest", [answers, "leave tool out"]),
        ("", "any = old, unchecked_origin, data = Old", "request: RelayRequest", [answers, "leave data out"]),
        ("", "any = old, unchecked_origin, rows = Old", "request: RelayRequest", [answers, "leave rows out"]),
        ("", "any = old, unchecked_origin, patches", "request: RelayRequest", [answers, "leave patches out"]),
        ("", "any = old, unchecked_origin, gives(Old)", "request: RelayRequest", [answers, "leave gives(..) out"]),
        ("", "any = old, unchecked_origin, no_store", "request: RelayRequest", [answers, "leave no_store out"]),
        ("", "any = old, no_store(any), unchecked_origin", "request: RelayRequest", [answers, "leave no_store out"]),
    ] {
        let (ok, stderr) = build_main("unchecked-message", &app(module, route, args));
        assert!(!ok, "{route} ({args}) compiled");
        // A long note is wrapped where the terminal's width says.
        let said = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
        for message in messages {
            assert!(said.contains(message), "{route} ({args}): no {message:?} in {stderr}");
        }
    }
    let of_corten_s = app("", word, "request: RelayRequest").replace("\"/old\"", "\"/corten/old\"");
    let (ok, stderr) = build_main("unchecked-message", &of_corten_s);
    assert!(!ok && stderr.contains("is under a path of Corten's own (/corten/..)"), "{stderr}");
}

/// A module that says `standalone` where it cannot be served without an app is told why, at the
/// word or at the handler, with the way out.
#[test]
fn a_module_that_cannot_be_served_without_an_app_says_why() {
    let app = |module: &str, args: &str, answer: &str| {
        format!(
            "use corten::{{prelude::*, security::Policy, Router}};\n\n#[corten::routes({module})]\nmod prices {{\n    #[route(\"/prices\")]\n    pub struct Prices;\n\n    #[route(\"/prices/list\", get = list)]\n    pub struct List;\n}}\n\n#[allow(unused_variables)]\nasync fn list({args}) -> {answer} {{\n    todo!()\n}}\n\nfn main() {{\n    let _ = Router::of(Policy::new()).api(prices::api);\n}}\n"
        )
    };
    let word = "api = Prices, standalone";
    let (ok, stderr) = build_main("standalone-message", &app(word, "ip: corten::ClientIp", "String"));
    assert!(ok, "{stderr}");
    let goes_with_api = "so it goes with api: #[corten::routes(api = ApiRoot, standalone)]";
    for (module, args, answer, messages) in [
        ("standalone", "", "String", ["may serve the module's routes", goes_with_api]),
        ("area = Prices, standalone", "", "String", ["may serve the module's routes", goes_with_api]),
        ("api = Prices, standalone, standalone", "", "String", ["standalone is given twice", "error"]),
        ("api = Prices, standalone = true", "", "String", ["says so: #[corten::routes(api = ApiRoot, standalone)]", "error"]),
        (word, "req: Req", "String", ["its handlers cannot take `Req`", "leave `standalone` out of #[corten::routes(..)]"]),
        (word, "", "HtmlResult", ["this handler answers a document", "or leave standalone out"]),
    ] {
        let (ok, stderr) = build_main("standalone-message", &app(module, args, answer));
        assert!(!ok, "{module} ({args}) -> {answer} compiled");
        // A long note is wrapped where the terminal's width says.
        let said = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
        for message in messages {
            assert!(said.contains(message), "{module} ({args}) -> {answer}: no {message:?} in {stderr}");
        }
    }
}
