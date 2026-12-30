//! What only the browser test serves, with the app run as `SMOKE_TRUSTED_TYPES=1` (`app::for_the_smoke`):
//! a live stream whose one event is larger than a page's usual patch and is followed by nothing,
//! a page whose handler is given text with an apostrophe, quotes, `&` and `<` in it, as an
//! argument and as the value an element gives its ref, a patch drawn with this area's
//! stylesheet, which a form on a page outside the area is answered with, a write that answers with its own
//! page, a filter whose form redraws one part and whose answer changes the address, and a dialog and a
//! `<details>` drawn closed that a form outside each asks for again, a screen whose data a
//! script reads (`corten/read`), a form whose fields a handler is given as its controls, and view
//! classes (`corten/views`) whose holes are in a form, past one and a form's whole text, beside
//! controls named after the members their paths read, a nav whose entry is current at an older
//! address of its page, one whose entry names an older address holding a raw NUL, navs whose
//! entries lead off the site, a page that says it loads the handlers runtime, with a page with
//! a form that loads the whole one, and pages whose layout alone knows who is asking, by a layout
//! read, or reads nothing of them, with that guest's own stream beside `<main>`, and answers nothing
//! may keep, drawn into the document of a page the browser may.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, OnceLock},
};

use corten::{
    Error, LayoutRead, LiveResponse, LiveSince, NavTo,
    feed::{Cursor, Feed, FeedResponse, Since},
    http::{StatusCode, request::Parts},
    prelude::*,
    script::{Ref, script},
    security::cookie::{self, SetCookie},
};
use futures_util::{StreamExt, stream};

use crate::account::Viewer;
use crate::layout::Layout;

#[corten::routes(area = Smoke, state = crate::app::Shared)]
pub mod url {
    #[route("/smoke")]
    pub struct Smoke;

    /// The real alerts document or part, with a known receipt rendered as still saving.
    #[route("/smoke/alerts/saving", get = crate::alerts::smoke_saving, patches)]
    pub struct SavingAlerts {
        pub saved: Option<u64>,
    }

    /// One event of 640 rows (it decodes to 52,395 bytes), then a quiet stream until the keepalive.
    #[route("/smoke/live/large", get = large)]
    pub struct LargeLive;

    /// A subscription with no publisher, to observe browser disconnect while idle.
    #[route("/smoke/feed/idle", get = idle_feed, rows = crate::market::Stock)]
    pub struct IdleFeed;

    #[route("/smoke/feed/idle/readers", get = idle_feed_readers)]
    pub struct IdleFeedReaders;

    /// A handler given text and a JSON value that have an apostrophe, quotes, `&` and `<` in them,
    /// and elements with the text or a `bool` each gives its ref.
    #[route("/smoke/quoted", get = quoted)]
    pub struct Quoted;

    /// Two elements with one data-on text and a JSON array argument, which the handler adds to.
    #[route("/smoke/pushed", get = pushed)]
    pub struct Pushed;

    /// A page for checking nested scope roots against elements inside and outside the component.
    #[route("/smoke/scope", get = scope_page)]
    pub struct ScopePage;

    /// A whole document whose refs scope is its html element, after a doctype.
    #[route("/smoke/scoped", get = scoped_page)]
    pub struct ScopedPage;

    /// A patch whose component is listed in this area only, for a `data-patch` form on a page
    /// outside it (the test writes the form into the watchlist).
    #[route("/smoke/styled", post = styled)]
    pub struct Styled;

    /// A form whose write answers with its own page, as a form drawn again with what it refused
    /// does: the page is whole with JavaScript too, so the runtime draws what the write changed
    /// around `<main>` (#1370).
    #[route("/smoke/written", get = unwritten, post = written)]
    pub struct Written;

    /// The same form on a page that reads itself again each second (`ReadAgain`), whose write's own
    /// page does too, so a write that failed in view can be seen to stay shown while the page reads
    /// itself again, after a write whose own page drew as well (#1370).
    #[route("/smoke/written/again", get = unwritten_again, post = written_again)]
    pub struct WrittenAgain;

    /// A page with a dialog drawn empty and closed and a `data-patch` form outside it that asks
    /// for it (#1371).
    #[route("/smoke/sheet", get = sheet_page)]
    pub struct SheetPage;

    /// The dialog drawn open, as the answer to a form that asks for it.
    #[route("/smoke/sheet/open", get = open_sheet)]
    pub struct OpenSheet;

    /// A filter whose form redraws one part of the page, and whose answer puts its address in
    /// place of the page's (#1406).
    #[route("/smoke/shelf", get = shelf)]
    pub struct Shelf {
        pub size: Option<u32>,
    }

    /// A page whose handler does not take who is asking: its layout shows them, by a layout read,
    /// and streams their own line beside `<main>`.
    #[route("/smoke/guest", get = guest_page)]
    pub struct GuestPage;

    /// A page for everyone in that layout, which so shows no one but streams all the same.
    #[route("/smoke/guest/everyone", get = everyone_page)]
    pub struct EveryonePage;

    /// The page for everyone, reading itself again each second (`ReadAgain`).
    #[route("/smoke/guest/again", get = again_page)]
    pub struct AgainPage;

    /// A page in another layout, by what it reads and what stays connected in it (`Around`).
    #[route("/smoke/guest/in/{around}", get = around_page)]
    pub struct GuestIn<'a> {
        pub around: &'a str,
    }

    #[route("/smoke/guest/line", get = guest_line, post = next_line)]
    pub struct GuestLine;

    /// A write from any of those pages, by what it does (`GUEST_WRITES`), and the layout of the page
    /// it leads to where that is not the guest's page.
    #[route("/smoke/guest/write/{what}", post = guest_write)]
    pub struct GuestWrites<'a> {
        pub what: &'a str,
        pub around: Option<&'a str>,
    }

    /// A sign-out to a page in one of those layouts, by a redirect the handler makes itself. The
    /// layout `missing` has no page (404), and `failing` one that fails (500).
    #[route("/smoke/guest/out/{to}", get = out_by_hand, post = out_by_hand)]
    pub struct OutByHand<'a> {
        pub to: &'a str,
    }

    /// How many times the server was asked for the page at `of`, for those that count it (`count`):
    /// a page the browser takes from its own cache is not asked for.
    #[route("/smoke/asked", get = asked)]
    pub struct Asked<'a> {
        pub of: &'a str,
    }

    /// Links that leave the page on screen: a download, and an answer with nothing (204).
    #[route("/smoke/file", get = file)]
    pub struct FileLink;

    #[route("/smoke/nothing", get = nothing)]
    pub struct NothingLink;

    /// A page whose write is sent on (`Req::resend_to`) to one that refuses it, with the app's error
    /// page, in the same layout and for the same viewer.
    #[route("/smoke/refused", get = refused_page, post = refused)]
    pub struct Refused {
        pub sent: Option<bool>,
    }

    /// A page the browser may keep, with links to those below and the forms of `StatementWrites`; with
    /// `live`, beside a live region. Its write answers that the statement is read again as a part.
    #[route("/smoke/kept", get = kept_page, post = statement_later)]
    pub struct KeptPage {
        pub live: Option<bool>,
    }

    /// The guest's statement: a page nothing may keep.
    #[route("/smoke/kept/statement", get = statement_page, no_store)]
    pub struct StatementPage;

    /// The same, reading itself again each second (`ReadAgain`).
    #[route("/smoke/kept/again", get = statement_again_page, no_store)]
    pub struct StatementAgainPage;

    /// A page the browser may keep, whose statement is a part it waits for.
    #[route("/smoke/kept/part", get = statement_part_page)]
    pub struct StatementPartPage;

    /// That part, which nothing may keep.
    #[route("/smoke/kept/part/now", get = statement_part, patches, no_store)]
    pub struct StatementPart;

    /// A write whose answer, which nothing may keep, says the statement as `what` says
    /// (`STATEMENT_WRITES`).
    #[route("/smoke/kept/write/{what}", post = statement_write, no_store)]
    pub struct StatementWrites<'a> {
        pub what: &'a str,
    }

    /// Signs the guest out, by a form the browser sends itself.
    #[route("/smoke/kept/out", post = kept_out)]
    pub struct KeptOut;

    /// The page's `<details>` drawn open, as the answer to a form that asks for it.
    #[route("/smoke/sheet/more", get = open_more)]
    pub struct OpenMore;

    /// A form whose fields a component without a script draws, and a handler given them as its
    /// controls; two calls name a field their form does not have as they take it.
    #[route("/smoke/fields", get = fields_page)]
    pub struct FieldsPage;

    /// A screen whose data (`Reading`) its page's script reads with `read()`; `missing` answers
    /// 404 instead, and `moved` a redirect, as middleware might send.
    #[route("/smoke/reading", get = reading, data = Reading)]
    pub struct Reading {
        pub missing: Option<bool>,
        pub moved: Option<bool>,
    }

    /// Views whose holes are in a form, past one and a form's whole text, with controls outside
    /// each form, joined to it by `form=`, named `firstElementChild`, `nextElementSibling` and
    /// `textContent` (#1531).
    #[route("/smoke/views", get = views_page)]
    pub struct ViewsPage;

    #[route("/smoke/shared-refs", get = shared_refs_page)]
    pub struct SharedRefsPage;

    #[route("/smoke/shared-refs/{instance}/replace", get = replace_shared_ref_part)]
    pub struct ReplaceSharedRefPart {
        pub instance: u32,
    }

    /// A nav whose entry, `/smoke/nav/here`, is current at older addresses of its page too
    /// (`NavTo::also`, #2119), each of which this route serves as well.
    #[route("/smoke/nav/{name}", get = nav_page)]
    pub struct NavPage<'a> {
        pub name: &'a str,
    }

    #[route("/smoke/nav-tie/{name}", get = nav_tie_page)]
    pub struct NavTiePage<'a> {
        pub name: &'a str,
    }

    /// A page under an older address of a nav entry, where another entry's own URL holds it more
    /// deeply: in a nav with other addresses, every URL is compared by the same key (#2119).
    #[route("/smoke/nav/{name}/team/people/{who}", get = nav_team)]
    pub struct NavTeam<'a> {
        pub name: &'a str,
        pub who: &'a str,
    }

    /// A page under the team nav's older address and outside its deeper entry, where the section
    /// that names that address is current by it alone (#2119).
    #[route("/smoke/nav/{name}/team/{page}", get = nav_team_page)]
    pub struct NavTeamPage<'a> {
        pub name: &'a str,
        pub page: &'a str,
    }

    /// Navs whose entries lead off this site in forms a browser reads as another host, never
    /// current, by the server and the runtime alike (#2119).
    #[route("/smoke/far/{name}", get = far_page)]
    pub struct FarPage<'a> {
        pub name: &'a str,
    }

    /// A nav whose entry is also current at an older address with characters HTML escapes in an
    /// attribute (`NavTo::also`, #2119).
    #[route("/smoke/amp/{name}", get = amp_page)]
    pub struct AmpPage<'a> {
        pub name: &'a str,
    }

    /// A nav whose entry names an older address holding a raw NUL, which is not a usable address,
    /// and the same address with the NUL escaped, which is (`NavTo::also`, #2119).
    #[route("/smoke/nul/{name}", get = nul_page)]
    pub struct NulPage<'a> {
        pub name: &'a str,
    }

    /// A page that says `<Corten handlers />`, with a script that imports only `keep` from
    /// `corten`, so it loads the handlers runtime (`corten::script::Runtime`), and a link and a form
    /// that work as plain HTML there; `form` draws a page that says `<Corten />`, with a form, and
    /// `whole` adds a `<corten-live>` drawn by `html!`, which gives the page the whole runtime as it
    /// renders. `again` adds a component that writes the mark of a
    /// page to read again itself, and `live` a `<corten-live>` written as raw HTML: neither is seen
    /// as the page renders, so the handlers runtime hands the page to the whole one. `inline` adds
    /// an inline module script that imports the handlers runtime by its URL
    /// (`corten::handlers_path()`), after `<Corten .. />` or, with `first`, before it. A form a
    /// script copies from a template there posts a submit key the handlers runtime filled, and the
    /// post answers with this page again, saying `sent`.
    #[route("/smoke/handlers", get = handlers_page, post = handlers_sent)]
    #[derive(Default)]
    pub struct HandlersPage {
        pub form: Option<bool>,
        pub whole: Option<bool>,
        pub again: Option<bool>,
        pub live: Option<bool>,
        pub inline: Option<bool>,
        pub first: Option<bool>,
        pub sent: Option<bool>,
    }
}

/// An older address of the nav page, written by hand as an app's own route might write it, in a
/// form the browser does not show as written: a character beyond ASCII (asked for
/// percent-encoded), a `..` segment written `%2e%2E` (resolved away), a trailing space (trimmed),
/// or with escaped unreserved characters a `Local` refuses (`%2e`, `%7e`, `%41`), which WebKit asks
/// for decoded and shows as written, so `NavTo::also` leaves such an address out; or one that leads
/// off this site (`//host/x`), which no nav compares.
struct OlderNav(&'static str);

impl corten::Route for OlderNav {
    type Data = corten::route::NoData;
    const PATH: &'static str = "/smoke/nav/{name}";
    fn write_href(&self, out: &mut String, _: bool) {
        out.push_str(self.0);
    }
}

/// The nav: the section `/smoke/nav`, which holds every address less deeply, and the entry, also
/// current at `/smoke/nav/café`, `/smoke/nav/settings`, `/smoke/nav/a|b` (a `Local`, whose `|`
/// Firefox and WebKit keep and Chromium encodes), `/smoke/nav/old%7chome` (a `Local` with a
/// lowercase escape, which WebKit shows as written and asks for as `%7C`) and `/smoke/nav/older`;
/// not at `/smoke/nav/%2e%2ex` and `/smoke/nav/%7eold%41`, which it names too but leaves out, as
/// WebKit asks for them decoded (`/smoke/nav/..x`, `/smoke/nav/~oldA`) and shows them as written.
async fn nav_page(req: Req, Params(_): Params<url::NavPage<'_>>) -> HtmlResult {
    let section = corten::Local::parse("/smoke/nav").expect("a local path");
    let piped = corten::Local::parse("/smoke/nav/a|b").expect("a local path");
    let lower = corten::Local::parse("/smoke/nav/old%7chome").expect("a local path");
    let (cafe, dotted, spaced) =
        (OlderNav("/smoke/nav/caf\u{e9}"), OlderNav("/smoke/old/%2e%2E/nav/settings"), OlderNav("/smoke/nav/older "));
    let (escaped_dots, unreserved) = (OlderNav("/smoke/nav/%2e%2ex"), OlderNav("/smoke/nav/%7eold%41"));
    let here = url::NavPage { name: "here" };
    let entry = corten::NavTo::page(&here).also(&cafe).also(&dotted).also(&piped).also(&lower).also(&spaced);
    let nav = req.nav_of([(corten::NavTo::section(&section), "Nav"), (entry.also(&escaped_dots).also(&unreserved), "Here")]);
    req.page(html! {
        <Layout req={&req} title="Nav" viewer={None} head="">
            <nav>for (link, label) in nav.links() { <a {..link}>{*label}</a> }</nav>
        </Layout>
    })
}

/// The team nav: Settings, a section also at `/smoke/nav/old%7c/team`, and People, a section at
/// `/smoke/nav/old%7c/team/people`, deeper, so current on every page under it in any spelling of
/// its `%7c`: WebKit asks for it as `%7C` and shows it as written, and a stored link may carry `%7C`.
async fn nav_team(req: Req, Params(_): Params<url::NavTeam<'_>>) -> HtmlResult {
    team_nav(req)
}

/// The team nav at a page under `/smoke/nav/old%7c/team` but not under People, such as
/// `/smoke/nav/old%7c/team/other`: only Settings's older address holds it.
async fn nav_team_page(req: Req, Params(_): Params<url::NavTeamPage<'_>>) -> HtmlResult {
    team_nav(req)
}

fn team_nav(req: Req) -> HtmlResult {
    let settings = corten::Local::parse("/smoke/nav/settings").expect("a local path");
    let team = corten::Local::parse("/smoke/nav/old%7c/team").expect("a local path");
    let people = corten::Local::parse("/smoke/nav/old%7c/team/people").expect("a local path");
    let nav =
        req.nav_of([(corten::NavTo::section(&settings).also(&team), "Settings"), (corten::NavTo::section(&people), "People")]);
    req.page(html! {
        <Layout req={&req} title="Nav team" viewer={None} head="">
            <nav>for (link, label) in nav.links() { <a {..link}>{*label}</a> }</nav>
        </Layout>
    })
}

#[derive(Id)]
struct NavTieCopiesId;

#[derive(Id)]
struct NavTieSeparateId;

async fn nav_tie_page(req: Req, Params(_): Params<url::NavTiePage<'_>>) -> HtmlResult {
    let settings = url::NavTiePage { name: "settings" };
    let old = url::NavTiePage { name: "before" };
    let legacy = url::NavTiePage { name: "legacy" };
    let first = corten::Local::parse("/smoke/nav-tie/legacy?view=first").expect("a local path");
    let ranked = || {
        req.nav_of([
            (NavTo::page(&settings).also(&legacy).also(&old), "Alias"),
            (NavTo::page(&first), "First own"),
            (NavTo::page(&legacy).also(&old), "Second own"),
        ])
    };
    let copies = [ranked(), ranked()];
    let other = req.nav_of([(NavTo::page(&legacy), "Separate"), (NavTo::page(&first), "Separate later")]);
    let mut other = other.links();
    let (separate, label) = other.next().expect("the separate nav's first entry");
    let (later, later_label) = other.next().expect("the other entry");
    let desktop: Vec<_> = copies[0].links().collect();
    let mobile: Vec<_> = copies[1].links().collect();
    let independent = req.nav(&legacy);
    req.page(html! {
        <Layout req={&req} title="Nav tie" viewer={None} head="">
            <div id={NavTieCopiesId}>
                for (links, label) in [(desktop, "Desktop"), (mobile, "Mobile")] {
                    // Render the first two entries after the third, in a different container.
                    <section aria-label={label}>
                        <aside>for (link, item) in &links[2..] { <a {..link}>{**item}</a> }</aside>
                        <nav>for (link, item) in &links[..2] { <a {..link}>{**item}</a> }</nav>
                    </section>
                }
            </div>
            <nav>
                <a {..later}>{*later_label}</a>
                <span id={NavTieSeparateId}><a {..separate}>{*label}</a></span>
            </nav>
            <a {..independent}>"Independent"</a>
            <a href={old}>"Earlier page"</a>
        </Layout>
    })
}

/// The NUL nav: the section `/smoke/nul` and Here, which names `/smoke/nul/raw<NUL>x` as an older
/// address and leaves it out, since engines ask for it at different addresses (Chromium and WebKit
/// with `%00`, Firefox cut at the NUL, `/smoke/nul/raw`), and `/smoke/nul/esc%00x`, the address
/// written with the escape, which it keeps. Here is current at `/smoke/nul/esc%00x` alone, the
/// section at every other page under it.
async fn nul_page(req: Req, Params(_): Params<url::NulPage<'_>>) -> HtmlResult {
    let section = corten::Local::parse("/smoke/nul").expect("a local path");
    let (raw, escaped) = (OlderNav("/smoke/nul/raw\0x"), OlderNav("/smoke/nul/esc%00x"));
    let here = url::NulPage { name: "here" };
    let nav =
        req.nav_of([(corten::NavTo::section(&section), "Nul"), (corten::NavTo::page(&here).also(&raw).also(&escaped), "Here")]);
    req.page(html! {
        <Layout req={&req} title="Nav nul" viewer={None} head="">
            <nav>for (link, label) in nav.links() { <a {..link}>{*label}</a> }</nav>
        </Layout>
    })
}

/// The amp nav: the section `/smoke/amp` and Here, also current at `/smoke/amp/a&copy;`, which the
/// browser keeps in a path as written and the server must escape in `data-nav-also`: unescaped, the
/// HTML parser would read `&copy;` as the copyright sign and the runtime would compare another address.
async fn amp_page(req: Req, Params(_): Params<url::AmpPage<'_>>) -> HtmlResult {
    let section = corten::Local::parse("/smoke/amp").expect("a local path");
    let older = corten::Local::parse("/smoke/amp/a&copy;").expect("a local path");
    let here = url::AmpPage { name: "here" };
    let nav = req.nav_of([(corten::NavTo::section(&section), "Amp"), (corten::NavTo::page(&here).also(&older), "Here")]);
    req.page(html! {
        <Layout req={&req} title="Nav amp" viewer={None} head="">
            <nav>for (link, label) in nav.links() { <a {..link}>{*label}</a> }</nav>
        </Layout>
    })
}

/// Entries whose URL leads off this site, `//corten.invalid/smoke/far/old`, the same with `/\` or
/// a tab after the first `/`, which the browser reads as that host's `/smoke/far/old`: in a nav with
/// other addresses (one of them also at `/smoke/far/older`, which is left out, and Here, whose other
/// address `//corten.invalid/smoke/far/old` is left out and `/smoke/far/before` kept), in one
/// without (beside `//[`, which no browser can parse as a URL), and as a lone `req.nav` link. At
/// `/smoke/far/old` and `/smoke/far/older` only the two sections are current, at `/smoke/far/before`
/// Here and the plain nav's section.
async fn far_page(req: Req, Params(_): Params<url::FarPage<'_>>) -> HtmlResult {
    let section = corten::Local::parse("/smoke/far").expect("a local path");
    let older = corten::Local::parse("/smoke/far/older").expect("a local path");
    let before = corten::Local::parse("/smoke/far/before").expect("a local path");
    let (slashes, backslash, tab, malformed) = (
        OlderNav("//corten.invalid/smoke/far/old"),
        OlderNav("/\\corten.invalid/smoke/far/old"),
        OlderNav("/\t/corten.invalid/smoke/far/old"),
        OlderNav("//["),
    );
    let here = url::FarPage { name: "here" };
    let aliased = req.nav_of([
        (corten::NavTo::section(&section), "Far"),
        (corten::NavTo::page(&slashes).also(&older), "Slashes"),
        (corten::NavTo::page(&backslash), "Backslash"),
        (corten::NavTo::page(&tab), "Tab"),
        (corten::NavTo::page(&here).also(&slashes).also(&before), "Here"),
    ]);
    let plain = req.nav_of([
        (corten::NavTo::section(&section), "Plain far"),
        (corten::NavTo::page(&slashes), "Plain slashes"),
        (corten::NavTo::page(&backslash), "Plain backslash"),
        (corten::NavTo::page(&tab), "Plain tab"),
        (corten::NavTo::page(&malformed), "Plain malformed"),
    ]);
    let lone = req.nav(&slashes);
    req.page(html! {
        <Layout req={&req} title="Nav far" viewer={None} head="">
            <nav>for (link, label) in aliased.links() { <a {..link}>{*label}</a> }</nav>
            <nav>for (link, label) in plain.links() { <a {..link}>{*label}</a> }</nav>
            <a {..lone}>"Lone"</a>
        </Layout>
    })
}

/// The components the smoke's pages draw.
pub const COMPONENTS: &[corten::Component] = &[
    Quoted,
    Pushed,
    ScopeProbe,
    StyledNote,
    ShipForm,
    Reader,
    FormNested,
    ChoiceRow,
    PickRow,
    DoneRow,
    PastForm,
    FormText,
    ScopedPage,
    SharedRefsPage,
    ShelfPart,
    GuestFollower,
    shared_ref_scope::COMPONENT,
    HandlersOnly,
    HandlersRow,
    handlers_twice::COMPONENT,
];

#[derive(Id)]
struct HandlersCountId;

/// What the copied form posts: only its submit key, which a `SubmitKey` refuses empty, so reading
/// the form is the check.
#[derive(Fields)]
#[allow(dead_code)]
struct HandlersSent {
    submit: SubmitKey,
}

/// A count a handler bumped, said to the page around it.
#[corten::script::event]
pub struct HandlersBumped {
    /// The count after the bump.
    pub n: u32,
}

/// A row for each bump, made from the view in the page's template.
#[component(view)]
pub(crate) fn HandlersRow(n: u32) -> impl Render {
    html! { <li key={n}>{n}</li> }
}

script!(mod handlers_twice = "handlers_twice.js");

/// A count a handler keeps (`keep()`), with a row per bump from a view (`corten/views`), a typed
/// event the page hears (`corten/events`) and a module beside the script, in a document that says
/// it loads the handlers runtime (unless `whole` draws a live fragment, which gives it the whole
/// one). Its link and its form work as plain HTML: a whole page load and a document submit. `again`
/// and `live` add what only the whole runtime acts on, written where the server does not see it.
#[component(js)]
pub(crate) fn HandlersOnly(whole: bool, again: bool, live: bool, sent: bool, before: String, after: String) -> impl Document {
    let count = refs();
    let sender = refs();
    let place = refs();
    let list = refs();
    let row = refs();
    let heard = refs();
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Handlers only"</title>
                {raw(before.as_str())}
                <Corten handlers />
                {raw(after.as_str())}
                if again {
                    <ReadsAgain />
                }
            </head>
            <body>
                <main on:HandlersBumped={js::heard(event, heard)}>
                    <button type="button" on:click={js::bump(count, list, row)}>"Add"</button>
                    <output id={HandlersCountId} ref={count}>"0"</output>
                    <output ref={heard} aria-label="Heard">"0"</output>
                    <ul ref={list}><HandlersRow n={0} /></ul>
                    <template ref={row}><HandlersRow n={0} /></template>
                    <a href={url::HandlersPage { form: Some(false), ..Default::default() }}>"Again"</a>
                    <form method="get"><button name="form" value="false">"Send"</button></form>
                    <template ref={sender}>
                        <form method="post">
                            {SubmitKey::template_field(HandlersSent::FIELDS.submit)}
                            <button>"Post the copy"</button>
                        </form>
                    </template>
                    <button type="button" on:click={js::copy(sender, place)}>"Copy the form"</button>
                    <div ref={place}></div>
                    if sent {
                        <p>"Sent"</p>
                    }
                    if live {
                        {raw(LIVE_TRADES)}
                    }
                    if whole {
                        <SeenLive />
                    }
                </main>
            </body>
        </html>
    }
}

/// The mark of a page to read again every two seconds, written by hand as `ReadAgain` writes it: a
/// component's own attribute, which nothing notes as the page renders.
#[component]
fn ReadsAgain() -> impl Render {
    html! { <noscript data-corten-read-again="2"><meta http-equiv="refresh" content="2"></noscript> }
}

/// The last trade, drawn by `html!`, which the page notes as it renders.
#[component]
fn SeenLive() -> impl Render {
    html! { <corten-live src={crate::app::url::Trades} since={0}><crate::home::LastTrade text="No trades yet." /></corten-live> }
}

/// The last trade, as raw HTML (`raw`), which nothing reads as the page renders.
const LIVE_TRADES: &str = r#"<corten-live src="/live/trades" since="0"><p id="last-trade">No trades yet.</p></corten-live>"#;

/// A form, in a document that loads the whole runtime.
#[component]
fn WithForm() -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"With a form"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <form method="get"><button name="sent" value="1">"Send"</button></form>
                </main>
            </body>
        </html>
    }
}

async fn handlers_page(req: Req, Params(page): Params<url::HandlersPage>) -> HtmlResult {
    count(&req);
    if page.form.unwrap_or(false) {
        return req.page(WithForm {});
    }
    let on = |flag: Option<bool>| flag.unwrap_or(false);
    // The other build of the runtime, imported by an inline script under the page's nonce: its
    // keep() is handed to the page's handlers (`cortenOther`), and it marks the page once its
    // `ready` resolves.
    let script = on(page.inline).then(|| {
        format!(
            r#"<script type="module" nonce="{}">import {{ keep, ready }} from "{}"; globalThis.cortenOther = {{ keep }}; ready.then(() => document.documentElement.setAttribute("data-other-ready", ""));</script>"#,
            req.nonce(),
            corten::handlers_path()
        )
    });
    let (before, after) = if on(page.first) { (script, None) } else { (None, script) };
    req.page(HandlersOnly {
        whole: on(page.whole),
        again: on(page.again),
        live: on(page.live),
        sent: on(page.sent),
        before: before.unwrap_or_default(),
        after: after.unwrap_or_default(),
    })
}

/// The copied form's post: refused (422) when its submit key came empty, else this page again.
async fn handlers_sent(req: Req, Form(_sent): Form<HandlersSent>) -> HtmlResult {
    req.redirect(&url::HandlersPage { sent: Some(true), ..Default::default() })
}

#[derive(Id)]
struct ScopedReadyId;

#[component(js)]
fn ScopedPage() -> impl Document {
    let ready = refs();
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Scoped document"</title>
                <Corten />
            </head>
            <body>
                <main><output id={ScopedReadyId} ref={ready} on:connect={js::ready(ready, signal)}></output></main>
            </body>
        </html>
    }
}

async fn scoped_page(req: Req) -> HtmlResult {
    req.page(ScopedPage {})
}

/// The text the handler is given, as itself and in a JSON array. `data-on` is single-quoted, so it
/// is written with `&#39;`, `&amp;` and `&lt;` and its JSON's quotes as they are.
const QUOTED: &str = r#"It's "<b>" & more"#;

#[derive(Id)]
struct QuotedId;

/// Writes what its handler was given into the page, for the test to compare: the arguments, and
/// each item with the text and the `bool` it gives its refs (`ref={said.with(..)}`), which
/// reach the script as a string and a boolean.
#[component(js)]
fn Quoted() -> impl Render {
    let (said, held) = refs();
    html! {
        <div>
            <output id={QuotedId} on:connect={js::show(target, QUOTED, [QUOTED], said, held)}></output>
            <ul>
                <li ref={said.with(QUOTED)}>{QUOTED}</li>
                <li ref={said.with("plain")}>"plain"</li>
            </ul>
            <ul>
                <li ref={held.with(true)}>"on"</li>
                <li ref={held.with(false)}>"off"</li>
            </ul>
        </div>
    }
}

/// Two elements with one `data-on` text and a JSON array argument, `[0]`: its handler adds to the
/// array it is given, and each element keeps its own.
#[component(js)]
fn Pushed() -> impl Render {
    html! {
        <div>
            <button type="button" data-push="first" on:click={js::push(target, [0])}>"push"</button>
            <button type="button" data-push="second" on:click={js::push(target, [0])}>"push"</button>
        </div>
    }
}

async fn pushed(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Pushed arguments" viewer={None} head="">
            <Pushed />
        </Layout>
    })
}

async fn quoted(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Quoted arguments" viewer={None} head="">
            <Quoted />
        </Layout>
    })
}

#[component(css)]
fn ScopeProbe() -> impl Render {
    html! {
        <div class={Frame}>
            <article class={List}>
                <p data-scope-probe="inside">"Inside"</p>
                <section><p data-scope-probe="section">"Inside a section"</p></section>
            </article>
            <p data-scope-probe="outside">"Outside"</p>
        </div>
    }
}

async fn scope_page(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Nested CSS scopes" viewer={None} head="">
            <ScopeProbe />
            <article><section><p data-scope-probe="other">"In another article"</p></section></article>
        </Layout>
    })
}

#[derive(Id)]
struct StyledNoteId;

/// A note styled by this area's stylesheet (`sections/smoke.css`), which no page outside the
/// area links.
#[component(css)]
fn StyledNote() -> impl Patch {
    html! { <p id={StyledNoteId} class={Note}>"Saved"</p> }
}

/// Answers with the note: the patch brings the area's stylesheet, so the note is styled on a page
/// outside the area as it is on one inside. Without JavaScript the form goes back to the
/// watchlist, where the test writes it.
async fn styled(req: Req) -> HtmlResult {
    req.patch_or(StyledNote {}, || async { req.redirect(&crate::app::url::Home::default()) }).await
}

#[derive(Id)]
struct SmokeSheetId;

#[derive(Id)]
struct SmokeMoreId;

/// The page: the triggers outside the dialog and the `<details>`, and the two their answers
/// replace.
async fn sheet_page(req: Req) -> HtmlResult {
    sheet(&req, false, false)
}

/// The sheet's page with the dialog (`sheet_open`) or the `<details>` (`more_open`) drawn
/// open, as a form that asks for one is answered without JavaScript.
fn sheet(req: &Req, sheet_open: bool, more_open: bool) -> HtmlResult {
    req.page(html! {
        <Layout req={req} title="Sheet" viewer={None} head="">
            <form method="get" action={url::OpenSheet} data-patch><button>"Preview"</button></form>
            if sheet_open {
                <Sheet />
            } else {
                <dialog id={SmokeSheetId}></dialog>
            }
            <form method="get" action={url::OpenMore} data-patch><button>"Unfold"</button></form>
            if more_open {
                <More />
            } else {
                <details id={SmokeMoreId}><summary>"More"</summary></details>
            }
        </Layout>
    })
}

/// The dialog drawn open, with a form inside it that asks for it again and a button that closes
/// it.
#[component]
fn Sheet() -> impl Patch {
    html! {
        <dialog id={SmokeSheetId} open>
            <p>"Preview"</p>
            <form method="get" action={url::OpenSheet} data-patch><button>"Again"</button></form>
            <button type="button" command="close" commandfor={SmokeSheetId}>"Close"</button>
        </dialog>
    }
}

/// The `<details>` drawn open.
#[component]
fn More() -> impl Patch {
    html! {
        <details id={SmokeMoreId} open>
            <summary>"More"</summary>
            <p>"Unfolded"</p>
        </details>
    }
}

/// Answers any form that asks with the dialog drawn open; without JavaScript, the sheet's page
/// with it open.
async fn open_sheet(req: Req) -> HtmlResult {
    req.patch_or(Sheet {}, || async { sheet(&req, true, false) }).await
}

/// Answers with the `<details>` drawn open; without JavaScript, the sheet's page with it open.
async fn open_more(req: Req) -> HtmlResult {
    req.patch_or(More {}, || async { sheet(&req, false, true) }).await
}

/// Who is asking, by the `guest` cookie the smoke's forms set, less what a rolling session adds.
#[derive(Clone, Hash)]
struct Guest(String);

impl<S: Sync> Identify<S> for Guest {
    async fn identify(parts: &Parts, _: &S) -> std::result::Result<Self, Refused> {
        let name = cookie::get(&parts.headers, "guest");
        name.map(|name| Guest(guest_in(name).to_string())).ok_or_else(|| Refused::sign_in(&url::GuestPage))
    }
}

/// The guest a session names: `ann`, and `ann.7` once it was sent anew.
fn guest_in(session: &str) -> &str {
    session.split_once('.').map_or(session, |(name, _)| name)
}

/// A line for everyone in a guest page's layout: a layout read that looks no one up.
pub struct GuestBanner;

impl LayoutRead for GuestBanner {
    type Value = &'static str;

    fn start(&self, _: &Parts) -> Option<impl Future<Output = Self::Value> + Send + 'static> {
        Some(async { "Open today" })
    }

    fn view(said: &Self::Value) -> impl Render + '_ {
        html! { <i>{*said}</i> }
    }
}

/// The shop every guest is in: a caller they share.
#[derive(Clone, Hash)]
struct GuestShop;

impl<S: Sync> Identify<S> for GuestShop {
    async fn identify(_: &Parts, _: &S) -> std::result::Result<Self, Refused> {
        Ok(GuestShop)
    }
}

/// The shop in a guest page's layout: a layout read that looks up a caller who is not the guest.
pub struct GuestTenant;

impl LayoutRead for GuestTenant {
    type Value = bool;

    fn start(&self, parts: &Parts) -> Option<impl Future<Output = Self::Value> + Send + 'static> {
        let parts = parts.clone();
        Some(async move { Caller::<GuestShop>::find(&parts, &()).await.is_ok() })
    }

    fn view(open: &Self::Value) -> impl Render + '_ {
        html! {
            if *open {
                <i>"The shop"</i>
            }
        }
    }
}

/// Who the guest pages' layout says is asking.
pub struct GuestName;

impl LayoutRead for GuestName {
    type Value = Option<String>;

    fn start(&self, parts: &Parts) -> Option<impl Future<Output = Self::Value> + Send + 'static> {
        // As the guide's cart count: nothing to look up without a cookie, nor on any other page.
        parts.headers.get(corten::http::header::COOKIE).filter(|_| parts.uri.path().starts_with("/smoke/guest"))?;
        let parts = parts.clone();
        Some(async move { Caller::<Guest>::find(&parts, &()).await.ok().map(|Caller(Guest(name))| name) })
    }

    fn view(name: &Self::Value) -> impl Render + '_ {
        // Nothing for no one, as where the read did not start: the header is then the same.
        html! {
            if let Some(name) = name {
                <b>{name}</b>
            }
        }
    }
}

/// How many lines were said: each guest's stream then says its own.
static LINES: LazyLock<tokio::sync::watch::Sender<u64>> = LazyLock::new(|| tokio::sync::watch::Sender::new(0));

#[derive(Id)]
struct GuestLineId;

#[component]
fn Line(text: &str) -> impl Patch {
    html! { <p id={GuestLineId}>{text}</p> }
}

/// The asking guest's own lines, as an app streams each visitor's notices.
async fn guest_line(guest: Option<Caller<Guest>>, since: LiveSince) -> LiveResponse {
    let name = guest.map_or_else(|| "no one".to_string(), |Caller(Guest(name))| name);
    corten::live_watch(LINES.subscribe(), since, |n| *n, move |n| Line { text: &format!("Line {n} for {name}") }.to_html())
}

/// Says the next line to every stream that is open.
async fn next_line(req: Req) -> HtmlResult {
    LINES.send_modify(|n| *n += 1);
    req.redirect(&url::GuestPage)
}

#[derive(Id)]
struct GuestSaidId;

#[derive(Id)]
struct GuestLinesId;

#[derive(Id)]
struct GuestFootId;

/// What the guest pages' buttons do ([`guest_write`]).
const GUEST_WRITES: [&str; 17] = [
    "ann",
    "bob",
    "out",
    "out-to-everyone",
    "out-in-place",
    "out-with-page",
    "out-resent",
    "out-said",
    "to-place",
    "save-resent",
    "theme",
    "theme-in-place",
    "roll",
    "roll-in-place",
    "to-everyone",
    "to-again",
    "save",
];

/// What the layout around a guest page reads, and what in it stays connected.
#[derive(Clone, Copy)]
struct Around {
    /// `who` is asking, the `tenant` they share, a `banner` for everyone, or `none`.
    reads: &'static str,
    /// A `live` region, one `again` on a page that reads itself again, one `inside` `<main>`, a
    /// script's own `connect`ion, or `still`: none.
    holds: &'static str,
}

impl Around {
    const GUEST: Self = Around { reads: "who", holds: "live" };

    /// `banner-live`, as [`url::GuestIn`] names it.
    fn named(name: &str) -> Option<Self> {
        let (reads, holds) = name.split_once('-')?;
        let of = |all: &[&'static str], one: &str| all.iter().copied().find(|said| *said == one);
        Some(Around {
            reads: of(&["who", "tenant", "banner", "none"], reads)?,
            holds: of(&["live", "again", "inside", "connect", "still"], holds)?,
        })
    }
}

/// Follows the asking guest's lines itself, from the layout, as an app's own script subscribes.
#[component(js)]
fn GuestFollower() -> impl Render {
    html! { <div on:connect={js::follow(target, url::GuestLine, signal)}><Line text="" /></div> }
}

/// The guest pages' document: none of what is around `<main>` differs from guest to guest but the
/// name the layout read draws, where it reads who is asking. `said` is the notice of the write that
/// led here, and `around` names its layout where it is not the guest's page's.
#[component]
fn GuestLayout<'a>(
    title: &'a str,
    said: Option<&'a corten::Notice>,
    around: Option<(&'a str, Around)>,
    again: Option<ReadAgain>,
) -> impl Document {
    let Around { reads, holds } = around.map_or(Around::GUEST, |(_, around)| around);
    let around = around.map(|(name, _)| name);
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>{title}</title>
                {again}
                <Corten />
            </head>
            <body>
                <header>
                    "Guest "
                    if reads == "who" {
                        {corten::later::<GuestName>()}
                    }
                    if reads == "tenant" {
                        {corten::later::<GuestTenant>()}
                    }
                    if reads == "banner" {
                        {corten::later::<GuestBanner>()}
                    }
                </header>
                if matches!(holds, "live" | "again") {
                    <corten-live src={url::GuestLine} role="status"><Line text="" /></corten-live>
                }
                if holds == "connect" {
                    <GuestFollower />
                }
                <main>
                    <h1>{title}</h1>
                    if holds == "inside" {
                        <corten-live src={url::GuestLine} role="status"><Line text="" /></corten-live>
                    }
                    if again.is_some() {
                        <p id={GuestLinesId}>{*LINES.borrow()}" lines"</p>
                    }
                    <p id={GuestSaidId}>{said}</p>
                    <form><textarea name="draft" aria-label="Draft"></textarea></form>
                    <a href={url::GuestPage}>"The guest's page"</a>
                    <a href={url::EveryonePage}>"The page for everyone"</a>
                    <a href={url::AgainPage}>"The page for everyone, read again"</a>
                    if let Some(around) = around {
                        <a href={url::GuestIn { around }}>"This page"</a>
                    }
                    for to in [around.unwrap_or("none-live"), "missing", "failing"] {
                        <form method="post" action={url::OutByHand { to }} data-patch><button>{to}</button></form>
                    }
                    for what in GUEST_WRITES {
                        <form method="post" action={url::GuestWrites { what, around }} data-patch><button>{what}</button></form>
                    }
                    <p id={GuestFootId}>"The foot"</p>
                </main>
            </body>
        </html>
    }
}

static ASKED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

/// Counts an answer of the page `req` asks for ([`url::Asked`]).
fn count(req: &Req) {
    *ASKED.lock().unwrap().entry(req.path().to_string()).or_default() += 1;
}

async fn asked(Params(at): Params<url::Asked<'_>>) -> Json<u64> {
    Json(ASKED.lock().unwrap().get(&at.of).copied().unwrap_or(0))
}

async fn file() -> corten::Media {
    corten::Media::new("text/csv", "a,b\n").attachment("lines.csv")
}

async fn nothing() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn guest_page(req: Req) -> HtmlResult {
    count(&req);
    req.page(GuestLayout { title: "Guest", said: req.notice(), around: None, again: None })
}

async fn around_page(req: Req, Params(at): Params<url::GuestIn<'_>>) -> HtmlResult {
    count(&req);
    if at.around == "failing" {
        return Err(Error::status(corten::http::StatusCode::INTERNAL_SERVER_ERROR));
    }
    let around = Around::named(&at.around).ok_or_else(Error::not_found)?;
    let again = (around.holds == "again").then_some(ReadAgain { after: std::time::Duration::from_secs(1) });
    req.page(GuestLayout { title: "In", said: req.notice(), around: Some((&at.around, around)), again })
}

async fn everyone_page(req: Req) -> Public<HtmlResult> {
    let page = GuestLayout { title: "Everyone", said: None, around: None, again: None };
    Public::new(std::time::Duration::from_secs(60), req.page(page))
}

async fn again_page(req: Req) -> Public<HtmlResult> {
    count(&req);
    let again = Some(ReadAgain { after: std::time::Duration::from_secs(1) });
    let page = GuestLayout { title: "Again", said: None, around: None, again };
    Public::new(std::time::Duration::from_secs(60), req.page(page))
}

/// Signs a guest in or out, with each kind of answer, or changes nothing about who is asking:
/// `theme` keeps another cookie, `roll` sends the session anew, and `save` leaves a notice.
async fn guest_write(req: Req, headers: corten::http::HeaderMap, Params(at): Params<url::GuestWrites<'_>>) -> HtmlResult {
    static TURNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let turn = TURNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let back = |cookie: SetCookie| match &at.around {
        Some(around) => Ok(req.redirect(&url::GuestIn { around })?.with_cookie(cookie)),
        None => Ok(req.redirect(&url::GuestPage)?.with_cookie(cookie)),
    };
    let back_saying = |text: &str| match &at.around {
        Some(around) => req.redirect_with_notice(&url::GuestIn { around }, text),
        None => req.redirect_with_notice(&url::GuestPage, text),
    };
    let said = |said: &'static str| html! { <p id={GuestSaidId}>{said}</p> };
    let out = SetCookie::remove("guest");
    let theme = SetCookie::new("guest-theme", &turn.to_string());
    let guest = guest_in(cookie::get(&headers, "guest").unwrap_or("ann"));
    let rolled = SetCookie::new("guest", &format!("{guest}.{turn}"));
    match at.what.as_str() {
        "out" => back(out),
        "out-to-everyone" => Ok(req.redirect(&url::EveryonePage)?.with_cookie(out)),
        "out-in-place" => {
            Ok(req.patch_or(said("Signed out in place"), || async { req.redirect(&url::GuestPage) }).await?.with_cookie(out))
        }
        "out-with-page" => {
            let page = GuestLayout { title: "Signed out", said: None, around: None, again: None };
            Ok(req.page(page)?.with_cookie(out))
        }
        "out-resent" => Ok(req.resend_to(&url::GuestWrites { what: "out-with-page", around: None })?.with_cookie(out)),
        "theme" => back(theme),
        "theme-in-place" => {
            Ok(req.patch_or(said("Kept in place"), || async { req.redirect(&url::GuestPage) }).await?.with_cookie(theme))
        }
        "roll" => back(rolled),
        "roll-in-place" => {
            Ok(req.patch_or(said("Kept in place"), || async { req.redirect(&url::GuestPage) }).await?.with_cookie(rolled))
        }
        "to-everyone" => req.redirect(&url::EveryonePage),
        "to-again" => req.redirect(&url::AgainPage),
        "to-place" => match &at.around {
            Some(around) => Ok(req.redirect(&url::GuestIn { around }.at(GuestFootId))?.with_cookie(theme)),
            None => Ok(req.redirect(&url::GuestPage.at(GuestFootId))?.with_cookie(theme)),
        },
        "save" => back_saying("Saved"),
        "save-resent" => req.resend_to(&url::GuestWrites { what: "save", around: at.around.as_deref() }),
        "out-said" => Ok(back_saying("Signed out")?.with_cookie(out)),
        name => back(SetCookie::new("guest", name)),
    }
}

/// A `303` of the app's own making, not `Req::redirect`'s.
struct ByHand(String);

impl corten::http::IntoResponse for ByHand {
    fn into_response(self) -> corten::http::Response {
        let out = SetCookie::remove("guest").header();
        let to = corten::http::HeaderValue::try_from(self.0).expect("a route's address");
        let headers = [(corten::http::header::LOCATION, to), (corten::http::header::SET_COOKIE, out)];
        (corten::http::StatusCode::SEE_OTHER, headers).into_response()
    }
}

impl corten::Answer for ByHand {
    const FORMAT: corten::answer::Format = corten::answer::Format::Html;
    type Inputs = corten::answer::AnyInputs;
    type Rows = corten::answer::NotAFeed;
    type Kind = corten::AnyAnswer;
}

async fn out_by_hand(Params(at): Params<url::OutByHand<'_>>) -> ByHand {
    ByHand(url::GuestIn { around: &at.to }.to_string())
}

async fn refused_page(req: Req, viewer: Option<Caller<Viewer>>) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Refused" viewer={viewer.as_deref()} head="">
            <form method="post" action={url::Refused { sent: None }} data-patch><button id="refused">"Send"</button></form>
        </Layout>
    })
}

async fn refused(req: Req, Params(at): Params<url::Refused>) -> HtmlResult {
    match at.sent {
        Some(true) => Err(Error::status(corten::http::StatusCode::FORBIDDEN)),
        _ => req.resend_to(&url::Refused { sent: Some(true) }),
    }
}

/// The ways a form gets a statement: a patch `in-main` or `beside` it, the same `slowly`, the
/// write's own page, the same `page-slowly`, or a redirect to the statement.
const STATEMENT_WRITES: [&str; 6] = ["in-main", "beside", "slowly", "with-page", "page-slowly", "to-statement"];

#[derive(Id)]
struct StatementId;

#[derive(Id)]
struct BesideId;

#[derive(Id)]
struct KeptNavId;

/// The guest's statement, or that there is none to show.
fn statement_of(guest: Option<&Guest>) -> String {
    guest.map_or_else(|| "No one's statement".to_string(), |Guest(name)| format!("Balance of {name}: 1,234.56"))
}

/// The page, with `head` in its `<head>`, `beside` beside `<main>`, its name in an element of the
/// layout that is the page's, and a live region where `live`.
#[component]
fn KeptLayout(title: &str, head: impl Render, beside: &str, live: bool, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>{title}</title>
                {head}
                <Corten />
            </head>
            <body>
                <header>
                    <p id={BesideId}>{beside}</p>
                    <nav page id={KeptNavId}>{title}</nav>
                    <form method="post" action={url::KeptOut}><button id="out">"Sign out"</button></form>
                </header>
                if live {
                    <corten-live src={url::GuestLine} role="status"><Line text="" /></corten-live>
                }
                <main>
                    <h1>{title}</h1>
                    {children}
                    <form><textarea name="draft" aria-label="Draft"></textarea></form>
                    <a id="to-kept" href={url::KeptPage { live: None }}>"A page"</a>
                    <a id="to-statement" href={url::StatementPage}>"The statement"</a>
                    <a id="to-again" href={url::StatementAgainPage}>"The statement, read again"</a>
                    <a id="to-part" href={url::StatementPartPage}>"A page that waits for it"</a>
                    <a id="leave" href={url::ScopePage} data-reload>"Leave"</a>
                    <a id="download" href={url::StatementPage} download>"Download it"</a>
                    <form method="post" action={url::KeptPage { live: None }} data-patch><button>"later"</button></form>
                    for what in STATEMENT_WRITES {
                        <form method="post" action={url::StatementWrites { what }} data-patch><button>{what}</button></form>
                    }
                </main>
            </body>
        </html>
    }
}

/// Each of these pages looks the guest up, or a link between them would load in full.
async fn kept_page(req: Req, _guest: Option<Caller<Guest>>, Params(at): Params<url::KeptPage>) -> HtmlResult {
    count(&req);
    req.page(html! {
        <KeptLayout title="A page" head={html! {}} beside="" live={at.live == Some(true)}><p id={StatementId}></p></KeptLayout>
    })
}

async fn statement_page(req: Req, guest: Option<Caller<Guest>>) -> HtmlResult {
    let said = statement_of(guest.as_deref());
    req.page(html! {
        <KeptLayout title="Statement" head={html! {}} beside="" live={false}><p id={StatementId}>{&said}</p></KeptLayout>
    })
}

async fn statement_again_page(req: Req, guest: Option<Caller<Guest>>) -> HtmlResult {
    let said = statement_of(guest.as_deref());
    let again = ReadAgain { after: std::time::Duration::from_secs(1) };
    req.page(html! {
        <KeptLayout title="Again" head={again} beside="" live={false}><p id={StatementId}>{&said}</p></KeptLayout>
    })
}

async fn statement_part_page(req: Req, _guest: Option<Caller<Guest>>) -> HtmlResult {
    req.page(html! {
        <KeptLayout title="In a part" head={html! {}} beside="" live={false}>
            <p id={StatementId}>{ReadAgain::now(url::StatementPart)}</p>
        </KeptLayout>
    })
}

async fn statement_part(req: Req, guest: Option<Caller<Guest>>) -> HtmlResult<Patches> {
    let said = statement_of(guest.as_deref());
    req.patch_or(html! { <p id={StatementId}>{&said}</p> }, || async { req.redirect(&url::StatementPartPage) }).await
}

async fn statement_later(req: Req) -> HtmlResult {
    let again = ReadAgain { after: std::time::Duration::from_secs(1) }.from(url::StatementPart);
    let later = html! {
        <p id={StatementId}>"It is on its way."</p>
        {again}
    };
    req.patch_or(later, || async { req.redirect(&url::KeptPage { live: None }) }).await
}

async fn statement_write(req: Req, guest: Option<Caller<Guest>>, Params(at): Params<url::StatementWrites<'_>>) -> HtmlResult {
    let said = &statement_of(guest.as_deref());
    let home = || async { req.redirect(&url::KeptPage { live: None }) };
    let what = at.what.as_str();
    if what.ends_with("slowly") {
        corten::time::sleep(std::time::Duration::from_millis(1500)).await;
    }
    match what {
        "beside" => req.patch_or(html! { <p id={BesideId}>{said}</p> }, home).await,
        "with-page" | "page-slowly" => req.page(html! {
            <KeptLayout title={said} head={html! { <meta name="description" content={said}> }} beside={said} live={false}>
                <p id={StatementId}>{said}</p>
            </KeptLayout>
        }),
        "to-statement" => req.redirect(&url::StatementPage),
        _ => req.patch_or(html! { <p id={StatementId}>{said}</p> }, home).await,
    }
}
/// To another page: Chromium keeps no document whose own address the browser goes to again.
async fn kept_out(req: Req) -> HtmlResult {
    Ok(req.redirect(&url::ScopePage)?.with_cookie(SetCookie::remove("guest")))
}

#[derive(Id)]
struct ShelfId;

/// The part the filter redraws, with the form, whose choice is the address's. In a patch
/// (`patched`) it puts the address it is drawn for in place of the page's; the page has it already,
/// with whatever else the visitor's link carried.
#[component(js)]
fn ShelfPart(size: u32, patched: bool) -> impl Patch {
    html! {
        <section id={ShelfId} on:connect={patched.then(|| js::address(url::Shelf { size: Some(size) }, signal))}>
            <form method="get" action={url::Shelf { size: None }} data-patch>
                <label>"Size" <input name="size" inputmode="numeric" value={size}></label>
                <button>"Show"</button>
            </form>
            <p>"Size " {size}</p>
        </section>
    }
}

/// The part as a patch, or the page with it: both are the page at the address the form asked for.
async fn shelf(req: Req, Params(at): Params<url::Shelf>) -> HtmlResult {
    let size = at.size.unwrap_or(1);
    req.patch_or(ShelfPart { size, patched: true }, || async {
        req.page(html! {
            <Layout req={&req} title="Shelf" viewer={None} head=""><ShelfPart size={size} patched={false} /></Layout>
        })
    })
    .await
}

/// A shipment's package: drawn by `PackageFields`, which knows nothing of the script that fills it.
#[derive(Fields)]
#[allow(dead_code)]
struct Shipment {
    service: String,
    weight: String,
    note: String,
    #[serde(default)]
    gift: bool,
    size: String,
    /// Drawn by no form: a group of it is empty.
    #[serde(default)]
    extras: Vec<String>,
    #[fields(rows)]
    #[serde(default)]
    parcels: std::collections::BTreeMap<u32, Parcel>,
}

#[derive(Fields)]
#[allow(dead_code)]
struct Parcel {
    weight: String,
}

/// The package's fields, as a component shared by forms with and without a script draws them: no
/// refs to thread through.
#[component]
fn PackageFields() -> impl Render {
    let f = Shipment::FIELDS;
    html! {
        <input name={f.weight} value="1">
        <textarea name={f.note}></textarea>
        <label><input type="checkbox" name={f.gift}>" Gift"</label>
        <label><input type="radio" name={f.size} value="small" checked>" Small"</label>
        <label><input type="radio" name={f.size} value="large">" Large"</label>
        <input name={f.parcels.at(&1).weight} value="1">
    }
}

#[derive(Id)]
struct ShipFormId;

#[derive(Id)]
struct LabelFormId;

#[derive(Id)]
struct JoinedId;

/// Fills the package when the service changes, given the fields as their controls. The two
/// buttons call a handler that takes an input with a field their form does not have as one: the
/// note, a textarea, and the weight, in a form without it. The rest say which form a field is
/// found in for an `on:` on the form itself, on a list inside it, on a button outside it that
/// `form=` joins to it, and on a label in another form whose control `form=` joins to this one;
/// and count a group no control has, and one whose name is the select's.
#[component(js)]
fn ShipForm() -> impl Render {
    let f = Shipment::FIELDS;
    let out = refs();
    let parcel = f.parcels.at(&1).weight;
    html! {
        <div>
            <form id={ShipFormId} on:dblclick={js::mark(f.weight, target)}>
                <select name={f.service} on:change={js::fill(f.service, f.weight, f.note, f.gift, f.size, parcel, out)}>
                    <option value="ground">"Ground"</option>
                    <option value="air">"Air"</option>
                </select>
                <PackageFields />
                <output ref={out}></output>
                <button type="button" on:click={js::weigh(f.note)}>"Weigh the note"</button>
                <ul on:click={js::mark(f.weight, target)}>
                    <li>"Mark from the list"</li>
                </ul>
                <button type="button" on:click={js::count(f.extras, target)}>"Count extras"</button>
                <button type="button" on:click={js::count(f.service, target)}>"Count services"</button>
            </form>
            <form><button type="button" on:click={js::weigh(f.weight)}>"Weigh elsewhere"</button></form>
            <button type="button" form={ShipFormId} on:click={js::mark(f.weight, target)}>"Mark from outside"</button>
            <form id={LabelFormId}>
                <input name={f.weight} value="5">
                <label for={JoinedId} on:click={js::mark(f.weight, target)}>"Mark from the label"</label>
            </form>
            <input id={JoinedId} type="checkbox" form={ShipFormId}>
        </div>
    }
}

async fn fields_page(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Fields" viewer={None} head="">
            <ShipForm />
        </Layout>
    })
}

#[derive(Id)]
struct LargeListId;

/// The rows: more than 16 KiB decoded, the size past which Playwright's WebKit on Windows held a
/// flushed brotli event back until more of the stream came (#1131).
#[component]
fn LargeList() -> impl Render {
    html! {
        <ul id={LargeListId}>
            for i in 0..640 {
                <li>"Row "{i}" of the large event, padded so the event decodes past sixteen KiB."</li>
            }
        </ul>
    }
}

async fn unwritten(req: Req) -> HtmlResult {
    written_page(&req, false, None)
}

async fn unwritten_again(req: Req) -> HtmlResult {
    written_page(&req, false, Some(ReadAgain { after: std::time::Duration::from_secs(1) }))
}

async fn written(req: Req) -> HtmlResult {
    written_page(&req, true, None)
}

async fn written_again(req: Req) -> HtmlResult {
    written_page(&req, true, Some(ReadAgain { after: std::time::Duration::from_secs(1) }))
}

/// The form, and once it is sent the write's own page, in the layout the smoke's other pages draw.
/// The write's page draws a component with a script the form's page has not loaded, so the test
/// can hold the page on its way in while the write is done, and leave it by a link to a page in
/// the same area, which a navigation swaps into this document. A page that reads itself again
/// posts to its own address, whose page reads itself again too.
fn written_page(req: &Req, written: bool, again: Option<ReadAgain>) -> HtmlResult {
    let reads_again = again.is_some();
    let inner = html! {
        if written {
            <p>"Written by the form's own page."</p>
            <Quoted />
        }
        <button>"Write"</button>
    };
    req.page(html! {
        <Layout req={req} title={if written { "Written" } else { "Write" }} viewer={None} head={again}>
            <a href={url::Quoted}>"Quoted arguments"</a>
            if reads_again {
                <form method="post" action={url::WrittenAgain} data-patch>{inner}</form>
            } else {
                <form method="post" action={url::Written} data-patch>{inner}</form>
            }
        </Layout>
    })
}

/// What `/smoke/reading` shows and its script reads: a name and enough rows that the answer is
/// larger than its headers, so the browser test can tell a 304 from a 200 by what it carried.
#[derive(ToJson)]
pub struct Reading {
    pub name: String,
    pub rows: Vec<String>,
}

#[derive(Id)]
struct ReaderId;

/// Reads `/smoke/reading`'s data when its button is pressed and writes what it got.
#[component(js)]
fn Reader() -> impl Render {
    let out = refs();
    html! {
        <div>
            <button type="button" on:click={js::show(out, url::Reading { missing: None, moved: None }, signal)}>"Read"</button>
            <output id={ReaderId} ref={out}></output>
        </div>
    }
}

async fn reading(req: Req, Params(at): Params<url::Reading>) -> HtmlResult<corten::Screen<Reading>> {
    if at.missing == Some(true) {
        return Err(Error::not_found());
    }
    let data =
        Reading { name: "Reading".into(), rows: (0..40).map(|i| format!("Row {i} of the screen a script reads")).collect() };
    let mut res = req.screen(&data, html! { <Layout req={&req} title="Reading" viewer={None} head=""><Reader /></Layout> })?;
    if at.moved == Some(true) {
        // A response replaced through `DerefMut` is not checked against the route's data, so a
        // script's read() must not follow it.
        *res = corten::http::IntoResponse::into_response(
            req.redirect::<corten::ForOne>(&url::Reading { missing: None, moved: None })?,
        );
    }
    Ok(res)
}

#[derive(Id)]
struct NestedFormId;

#[derive(Id)]
struct PastFormId;

#[derive(Id)]
struct TextFormId;

/// A hole two elements into a form: its class reads the form's first child.
#[component(view)]
fn FormNested<'a>(label: &'a str, selected: bool) -> impl Render {
    html! {
        <form id={NestedFormId} class={selected.then_some("danger")}>
            <p><span>{label}</span></p>
        </form>
    }
}

#[component(view, css = StyledNote)]
fn ChoiceRow(id: u32, selected: bool) -> impl Render {
    html! {
        <li key={id} class={selected.then_some(Note)}>
            <span class={selected.then_some("danger")}>{id}</span>
        </li>
    }
}

/// A row whose selection lives on its element (`#[local]`): `fill` leaves it alone, so a new row
/// shows the template's value and a row `replace` keeps holds on to its own.
#[component(view)]
fn PickRow<'a>(id: u32, label: &'a str, #[local] picked: bool) -> impl Render {
    html! {
        <li key={id} class={picked.then_some("danger")}>
            <span>{label}</span>
        </li>
    }
}

/// A `bool` in `value`: the word a form reads, on an input and on a button.
#[component(view)]
fn DoneRow(id: u32, done: bool) -> impl Render {
    html! {
        <li key={id}>
            <input type="hidden" name="done" value={done}>
            <button type="button" value={done}>{id}</button>
        </li>
    }
}

/// A hole after a form: its class steps from the form to the element after it.
#[component(view)]
fn PastForm<'a>(note: &'a str) -> impl Render {
    html! {
        <div>
            <form id={PastFormId}></form>
            <p>{note}</p>
        </div>
    }
}

/// A form whose whole text is the hole, drawn empty.
#[component(view)]
fn FormText<'a>(text: &'a str) -> impl Render {
    html! { <form id={TextFormId}>{text}</form> }
}

/// Views, and outside them a control joined to each form for every member a view's
/// path reads: each is the form's member of that name.
async fn views_page(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Views" viewer={None} head="">
            <FormNested label="Nested" selected />
            <PastForm note="Past" />
            <FormText text="" />
            <ul data-choices><ChoiceRow id={1} selected /></ul>
            <template data-choice><ChoiceRow id={0} selected={false} /></template>
            <ul data-picks><PickRow id={1} label="One" picked /></ul>
            <template data-pick><PickRow id={0} label="" picked={false} /></template>
            <ul data-dones><DoneRow id={1} done={false} /></ul>
            <template data-done><DoneRow id={0} done={false} /></template>
            <input type="hidden" name="classList" value="kept" form={NestedFormId}>
            <input type="hidden" name="firstElementChild" value="kept" form={NestedFormId}>
            <input type="hidden" name="nextElementSibling" value="kept" form={NestedFormId}>
            <input type="hidden" name="textContent" value="kept" form={NestedFormId}>
            <input type="hidden" name="firstElementChild" value="kept" form={PastFormId}>
            <input type="hidden" name="nextElementSibling" value="kept" form={PastFormId}>
            <input type="hidden" name="textContent" value="kept" form={PastFormId}>
            <input type="hidden" name="firstElementChild" value="kept" form={TextFormId}>
            <input type="hidden" name="nextElementSibling" value="kept" form={TextFormId}>
            <input type="hidden" name="textContent" value="kept" form={TextFormId}>
        </Layout>
    })
}

fn quiet_feed() -> &'static Feed<crate::market::Stock> {
    static FEED: OnceLock<Feed<crate::market::Stock>> = OnceLock::new();
    FEED.get_or_init(|| Feed::new([]))
}

async fn idle_feed() -> FeedResponse<crate::market::Stock> {
    let feed = quiet_feed();
    feed.live(Since(Some(Cursor::new(feed.generation(), 0))))
}

async fn idle_feed_readers() -> Json<usize> {
    Json(quiet_feed().subscribers())
}

/// One large event and then nothing: the browser must show it without more of the stream coming.
async fn large() -> LiveResponse {
    corten::live(stream::once(async { LargeList {}.to_html() }).chain(stream::pending())).ends_with_client()
}

#[derive(Id)]
struct SharedRefPartId(u32);

script!(mod shared_ref_scope = "shared_ref_scope.js");

fn opaque_markup(view: impl Render) -> impl Render {
    view
}

macro_rules! scope_button {
    ($label:literal) => {
        html! { <button type="button" on:click={shared_ref_scope::run(scope)}>{$label}</button> }
    };
}

fn scope_button() -> impl Render {
    scope_button!("Check function handler scope")
}

#[component(js)]
fn SharedRefsPage<'a>(req: &'a Req, instance: u32, replaced: bool) -> impl Render {
    let out = refs();
    let part: Ref<el::HTMLParagraphElement> = refs();
    let opaque = opaque_markup(html! {
        <button type="button" on:click={shared_ref_scope::run(scope)}>"Check opaque handler scope"</button>
    });
    let factory = || scope_button!("Check closure handler scope");
    let save = refs();
    let detached = req.rendered(html! {
        <button type="button" ref={save} disabled>"Owner save"</button>
        <button type="button" on:click={js::mark_save(save, scope)}>"Check detached save"</button>
    });
    html! {
        <section>
            <output ref={out}></output>
            <button type="button" on:click={js::show_part(part, out)}>"Read part"</button>
            <form method="get" action={url::ReplaceSharedRefPart { instance }} data-patch><button>"Replace part"</button></form>
            if instance == 2 {
                <PartBoundary on:change={shared_ref_scope::run(scope)}>
                    <SharedRefPart bundle={SharedRefsPageRefs} instance={instance} replaced={replaced} />
                    <button type="button" on:click={shared_ref_scope::run(scope)}>"Check inline handler scope"</button>
                    {opaque}
                    {scope_button!("Check macro handler scope")}
                    {scope_button()}
                    {detached}
                    {factory()}
                </PartBoundary>
            } else {
                <SharedRefPart bundle={SharedRefsPageRefs} instance={instance} replaced={replaced} />
            }
        </section>
    }
}

#[component(root)]
fn DocumentKey() -> impl Render {
    html! { <span on:document:keydown={shared_ref_scope::run(scope)}></span> }
}

#[component]
fn PartBoundary<'a>(on_change: Handler<'a>, children: impl Render) -> impl Render {
    let boundary = refs();
    let save = refs();
    html! {
        <div ref={boundary}>
            <button type="button" ref={save} disabled>"Child save"</button>
            <input aria-label="Check shared handler scope" on:change={on_change}>
            <DocumentKey />
            {children}
        </div>
    }
}

#[component(js = SharedRefsPage)]
fn SharedRefPart(bundle: SharedRefsPageRefs, instance: u32, replaced: bool) -> impl Patch {
    let status = if replaced { "Replacement" } else { "Original" };
    html! { <p id={SharedRefPartId(instance)} ref={bundle.part()} on:click={js::mark(scope)}>{status} " " {instance}</p> }
}

fn shared_refs_document(req: &Req, replaced: Option<u32>) -> HtmlResult {
    req.page(html! {
        <Layout req={req} title="Shared patch refs" viewer={None} head="">
            <a href={url::ReplaceSharedRefPart { instance: 1 }}>"Navigate with part"</a>
            <SharedRefsPage req={req} instance={1} replaced={replaced == Some(1)} />
            <SharedRefsPage req={req} instance={2} replaced={replaced == Some(2)} />
        </Layout>
    })
}

async fn shared_refs_page(req: Req) -> HtmlResult {
    shared_refs_document(&req, None)
}

async fn replace_shared_ref_part(req: Req, Params(at): Params<url::ReplaceSharedRefPart>) -> HtmlResult {
    let instance = at.instance;
    req.patch_or(SharedRefPart { bundle: SharedRefsPageRefs, instance, replaced: true }, || async {
        shared_refs_document(&req, Some(instance))
    })
    .await
}

#[cfg(test)]
mod tests {
    use corten::Mode;

    use super::url;
    use crate::market::Market;

    /// The smoke's patches answer a browser without JavaScript with a page or a redirect, never the
    /// bare fragment (which a debug build refuses with a 500): the styled note's form goes back to
    /// the watchlist, and Preview and Unfold draw the sheet's page with the dialog or the
    /// `<details>` open. The runtime's request still gets the patch.
    #[tokio::test]
    async fn the_smokes_patches_answer_a_plain_request_with_a_page_or_a_redirect() {
        let app = crate::app::app_with(Market::new(), crate::alerts::AlertStore::new(crate::alerts::LAG), true).test();
        let plain = app.post(&url::Styled).await;
        assert_eq!(plain.status(), 303, "{}", plain.text());
        assert_eq!(plain.headers()["location"], "/");
        let patch = app.post(&url::Styled).mode(Mode::Action).await;
        assert_eq!(patch.status(), 200, "{}", patch.text());
        assert!(patch.headers().contains_key("corten-patch") && patch.text().contains(">Saved</p>"), "{}", patch.text());
        let (sheet, more) = (app.get(&url::OpenSheet).await, app.get(&url::OpenMore).await);
        for (to, open) in [(sheet, "<p>Preview</p>"), (more, "<p>Unfolded</p>")] {
            assert_eq!(to.status(), 200, "{}", to.text());
            assert!(!to.headers().contains_key("corten-patch"), "a page: {}", to.text());
            assert!(to.text().contains(" open>") && to.text().contains(open), "drawn open: {}", to.text());
        }
    }

    /// The filter's part puts its address in the page's place only in a patch: the page at that
    /// address has it already.
    #[tokio::test]
    async fn the_shelf_changes_the_address_only_in_a_patch() {
        let app = crate::app::app_with(Market::new(), crate::alerts::AlertStore::new(crate::alerts::LAG), true).test();
        let page = app.get(&url::Shelf { size: Some(3) }).await;
        let page = page.text();
        assert!(page.contains("<p>Size 3</p>") && !page.contains("shelf_part.address"), "{page}");
        let patch = app.get(&url::Shelf { size: Some(3) }).mode(Mode::Action).await;
        let patch = patch.text();
        assert!(patch.contains(r#"shelf_part.address("/smoke/shelf?size=3",$s)"#) && patch.contains("<p>Size 3</p>"), "{patch}");
    }
}
