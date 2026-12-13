//! The measurements, laid out as a mill test certificate: the paper that travels with a plate
//! of steel and says what was measured, how, and on which heat. The latest run of each workload
//! group comes first, every number from its report in `bench/results/`; then the earlier rounds,
//! every number from `docs/performance.md` and the README. The tests below hold each to its file,
//! with the commits they were measured at and the conditions. A chart shows every app of its
//! round, the ones ahead of Corten included; what it leaves out of a round, it says.
use std::sync::LazyLock;

use corten::prelude::*;

use crate::{layout::Static, links};

/// Where the certificate starts, for the bar's link.
#[derive(Id)]
pub struct CertificateId;

/// The changelog, whose newest release heading names the current release.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// The newest release `CHANGELOG.md` records, and the day it was published: its first heading
/// written `## 0.3.2 (2026-12-09)`. Read from the file, so the sheet names a new release as soon
/// as its notes are recorded on `main`.
pub static RELEASE: LazyLock<Option<(&'static str, &'static str)>> = LazyLock::new(|| {
    CHANGELOG.lines().find_map(|line| {
        let (version, date) = line.strip_prefix("## ")?.split_once(" (")?;
        let date = date.strip_suffix(')')?;
        let numbered = version.split('.').count() == 3
            && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        numbered.then_some((version, date))
    })
});

/// One workload group's latest published run, as `bench/results/README.md` lists it: the group,
/// its directory there, what it measures, the size of the host, the day the run started (UTC),
/// the commit it measured, and Corten's result. Each number is its report's, measured, none
/// estimated (the tests below hold them to it), and the result is the README's for the group.
pub struct Group {
    pub name: &'static str,
    pub dir: &'static str,
    pub measures: &'static str,
    pub host: &'static str,
    pub date: &'static str,
    pub commit: &'static str,
    pub corten: &'static str,
}

/// Every group of the results index, in its order.
pub const GROUPS: [Group; 9] = [
    Group {
        name: "Catalog Page",
        dir: "catalog-page",
        measures: "Lean HTML rendering from memory and an HTTP upstream",
        host: "c-32",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "At 64 users, 41,451 successful requests a second from memory and 12,601 over HTTP, ahead of axum + Maud's 36,059 and 11,608. FastAPI's failures leave the baseline incomplete.",
    },
    Group {
        name: "Localized Marketplace",
        dir: "localized-marketplace",
        measures: "Localized HTML and neutral JSON under production load",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "At 64 users, the highest median requests a second in all four cases, with Topcoat second in each: HTML from memory 25,132 against 6,445, HTML over HTTP 6,957 against 3,942, JSON from memory 30,197 against 23,246, JSON over HTTP 12,070 against 6,459. The report marks other adapters' failed 256-user profiles.",
    },
    Group {
        name: "Hardening",
        dir: "hardening",
        measures: "Bounded HTTP resilience, directly and through a deployed edge",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "Qualified, 12/12 cells observed. The matrix observed 108/108 cells, with production gaps for Spring.",
    },
    Group {
        name: "JSON API",
        dir: "json-api",
        measures: "JSON API throughput, request latency, and server cost",
        host: "c-32",
        date: "2026-12-11",
        commit: "ac299f4fc886",
        corten: "At 64 users, ahead from memory (catalog-v1 51,459 requests a second against ntex's 48,832; marketplace-v2 41,091 against ntex's 33,430) and behind over an HTTP upstream (catalog-v1 3,997 against ASP.NET's 7,854; marketplace-v2 3,557 against 5,062). FastAPI's results were incomplete and are excluded.",
    },
    Group {
        name: "Mixed Production",
        dir: "mixed-production",
        measures: "Mixed production journeys and steady operation rates",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "53/53 functional checks; all nine adapters passed them, and the group passed its functional gate. Its load-paced rates are not throughput comparisons.",
    },
    Group {
        name: "Fullstack Browser",
        dir: "fullstack-browser",
        measures: "Native Marketplace journeys across browser profiles",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "24/24 cases. The group captured 228/240 and did not qualify because Leptos's 12 JavaScript cases failed.",
    },
    Group {
        name: "Client Heavy",
        dir: "client-heavy",
        measures: "Mounting and updating interactive browser screens",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "The lowest diagnostic medians for mount-ready (41.0 ms against React's 42.1 ms) and for creating 1000 rows (57.8 ms against Solid's 60.2 ms). Three samples per adapter, not a ranking.",
    },
    Group {
        name: "Live Delivery",
        dir: "live-delivery",
        measures: "Delivery and slow-reader behavior with bounded browser fan-out",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "At four clients, the lowest container CPU time (53.9 ms against Leptos's 55.1 ms); p95 27.5 ms against Leptos's 22.7 ms. One run per fan-out level, so small gaps are not conclusive.",
    },
    Group {
        name: "Recoverable Live",
        dir: "recoverable-live",
        measures: "Reconnect, replay, and snapshot recovery plus bounded fan-out",
        host: "c-8",
        date: "2026-12-13",
        commit: "12de6b2574ff",
        corten: "6/6 journeys; recovered from a disconnect in 30.2 ms (other adapters 9.9 to 77.5 ms). One run per fan-out level.",
    },
];

/// The runs the groups' results come from, as the sheet's header lists them: each commit, the
/// day it ran and how many groups it measured, in the order the groups first name them.
fn runs() -> Vec<(&'static str, &'static str, usize)> {
    let mut runs: Vec<(&str, &str, usize)> = Vec::new();
    for group in &GROUPS {
        match runs.iter_mut().find(|run| run.0 == group.commit && run.1 == group.date) {
            Some(run) => run.2 += 1,
            None => runs.push((group.commit, group.date, 1)),
        }
    }
    runs
}

/// Where Corten trails in the groups' latest runs, beyond the JSON API's HTTP upstream, which the
/// certificate says with the issues behind it: the group's directory, and what its report shows.
const TRAILING: [(&str, &str); 3] = [
    (
        "recoverable-live",
        "In Recoverable Live, Leptos, Phoenix and ASP.NET recovered from a disconnect sooner than Corten's 30.2 ms (9.9, 18.1 and 25.7 ms), and ASP.NET and Leptos had a lower p95 at each fan-out level.",
    ),
    (
        "live-delivery",
        "In Live Delivery at four clients, Leptos's p95 was 22.7 ms and Gin's 26.6 against Corten's 27.5, and Gin's container was sampled holding less memory (7.4 MiB against 9.2).",
    ),
    (
        "localized-marketplace",
        "In Localized Marketplace, Leptos's p95 for JSON from memory at 64 users was lower (4.61 ms against 5.54), at fewer requests a second.",
    ),
];

/// What the JSON API's run shows over its HTTP upstream: how many apps served more requests a
/// second than Corten in each payload, the most of them, and Corten's.
const JSON_UPSTREAM: &str = "Over an HTTP upstream in JSON API, five apps served more catalog-v1 requests a second than Corten's 3,997, ASP.NET the most at 7,854, and three served more marketplace-v2 requests than its 3,557, ASP.NET the most at 5,062.";

/// What the JSON API's run shows from memory where another app was ahead.
const JSON_MEMORY: &str = "From memory, ntex's p95 for catalog-v1 was lower (1.77 ms against 1.84). Over the upstream, Gin held less memory at its peak (15.96 MiB against 23.15 for catalog-v1, 15.61 against 22.43 for marketplace-v2), and so did Drogon for marketplace-v2 (18.46 MiB).";

/// The README's table: what was measured, and the result. The page's JSON carries it.
pub const MEASURED: [(&str, &str); 6] = [
    ("Item pages rendered from memory", "20,705 a second, 47 µs of CPU each"),
    ("The same item as JSON", "26,385 a second"),
    ("Memory after the first request", "1.3 MiB"),
    ("JavaScript the item page loaded", "14.1 KB (gzip)"),
    ("Interactive on a throttled phone, on desktop", "468 ms, 59 ms"),
    ("Taking over 1,000 server-rendered rows", "10.2 ms, 101 bytes of memory per row"),
];

/// Round r16 on the server, every app of it, most pages first (`docs/performance.md`, On the
/// server and CPU and memory per request): the app, item pages a second from memory at 64
/// users, the CPU it took to serve 300 pages a second, its memory after the first request and
/// the time from process start to its first page. Each cell is the document's.
const SERVED: [ServedRow; 18] = [
    ("axum 0.8 + Maud 0.27", "27,327", "3.6%", "1.34 MiB", "6.3 ms"),
    ("Corten", "20,705", "4.2%", "1.277 MiB", "8.6 ms"),
    ("Drogon 1.9", "17,870", "4.3%", "3.258 MiB", "31 ms"),
    ("Topcoat 0.11", "5,647", "8.4%", "1.5 MiB", "8.1 ms"),
    ("Gin 1.12", "4,687", "8.5%", "1.941 MiB", "10 ms"),
    ("ASP.NET Core 10", "4,115", "25%", "30.67 MiB", "724 ms"),
    ("Phoenix 1.8", "1,478", "36%", "125.3 MiB", "1.3 s"),
    ("Leptos 0.8", "1,356", "25%", "1.488 MiB", "8.0 ms"),
    ("Astro 7", "1,202", "29%", "36.5 MiB", "319 ms"),
    ("Spring Boot 4.1", "1,023", "51%", "140.8 MiB", "7.5 s"),
    ("SvelteKit 3", "815", "43%", "25.63 MiB", "201 ms"),
    ("TanStack Start", "696", "50%", "27.58 MiB", "237 ms"),
    ("React Router 7", "530", "61%", "33.17 MiB", "357 ms"),
    ("Rails 8.1", "440", "75%", "63.83 MiB", "1.1 s"),
    ("Nuxt 4", "325", "100%, 291/s served", "36.49 MiB", "348 ms"),
    ("Django 6.1", "311", "93%", "65.66 MiB", "1.1 s"),
    ("Next.js 16", "failed (191)", "failed (89%, 159/s served)", "52.58 MiB", "705 ms"),
    ("Laravel 13", "failed", "failed", "96.2 MiB", "863 ms"),
];

/// Time to interactive on the throttled phone, in milliseconds, for the eighteen apps of round
/// r16, fastest first (`docs/performance.md`, In the browser).
const PHONE: [(&str, u32); 18] = [
    ("ASP.NET Core 10", 447),
    ("Drogon 1.9", 450),
    ("Django 6.1", 451),
    ("Topcoat 0.11", 455),
    ("Corten", 468),
    ("Spring Boot 4.1", 642),
    ("axum 0.8 + Maud 0.27", 643),
    ("Gin 1.12", 645),
    ("Astro 7", 683),
    ("Laravel 13", 884),
    ("SvelteKit 3", 887),
    ("Phoenix 1.8", 955),
    ("React Router 7", 1106),
    ("Rails 8.1", 1182),
    ("Next.js 16", 1437),
    ("Nuxt 4", 1563),
    ("Leptos 0.8", 1926),
    ("TanStack Start", 2401),
];

/// The commits the numbers were measured at (`docs/performance.md`), round r16 then browser-4,
/// each with the version its workspace manifest gave: both trees predate the 0.2.0 release, so
/// what they measured is not the current release the sheet names above them.
const MEASURED_AT: [(&str, &str, &str); 2] = [("eea6adb", "0.1.0", "round r16"), ("3fb4b1ac", "0.1.0", "round browser-4")];

/// The apps of round browser-4, in its table's order. The last is the floor: hand-written code.
const APPS: [&str; 7] = ["Corten", "Solid 1.9", "Svelte 5", "Vue 3.5", "React 19", "Remix 3", "Plain JS"];

/// A screen the browser changes, round browser-4, every row of the document's table, a result
/// for each of `APPS`. Lower is better in every row.
const CLIENT: [(&str, [&str; 7]); 12] = [
    ("Take over 1,000 server-rendered rows", ["10.2 ms", "16.2 ms", "19.3 ms", "21.6 ms", "54.8 ms", "131 ms", "1.1 ms"]),
    ("First click on a taken-over row", ["1.4 ms", "1.0 ms", "2.4 ms", "2.2 ms", "4.4 ms", "11.7 ms", "0.3 ms"]),
    ("Change 1 row of 10,000", ["0.2 ms", "0.2 ms", "1.0 ms", "2.4 ms", "8.4 ms", "77.8 ms", "0.2 ms"]),
    ("Change 100 rows of 10,000", ["0.5 ms", "0.7 ms", "1.4 ms", "3.2 ms", "7.4 ms", "78.6 ms", "0.4 ms"]),
    ("Update every 10th of 1,000", ["0.6 ms", "0.5 ms", "0.5 ms", "0.8 ms", "1.6 ms", "7.1 ms", "0.3 ms"]),
    ("Select a row", ["0.2 ms", "0.2 ms", "0.6 ms", "0.4 ms", "0.7 ms", "6.8 ms", "0.1 ms"]),
    ("Swap two rows", ["0.3 ms", "0.5 ms", "0.5 ms", "0.5 ms", "7.5 ms", "5.9 ms", "0.2 ms"]),
    ("Create 1,000 rows", ["5.0 ms", "4.4 ms", "5.8 ms", "8.3 ms", "10.5 ms", "11.6 ms", "3.8 ms"]),
    ("Create 10,000 rows", ["48.4 ms", "41.6 ms", "57.7 ms", "85.4 ms", "284 ms", "123 ms", "37.5 ms"]),
    ("Dashboard: 200 prices tick", ["0.4 ms", "0.7 ms", "0.8 ms", "1.0 ms", "0.6 ms", "12.6 ms", "0.3 ms"]),
    ("Memory per row", ["101 B", "928 B", "1,229 B", "1,876 B", "2,031 B", "2,413 B", "166 B"]),
    ("JavaScript, gzip", ["17.9 KB", "6.8 KB", "20.6 KB", "26.2 KB", "68.4 KB", "28.4 KB", "1.1 KB"]),
];

/// The rows of that table the page draws, and what each is called above its bars. Each is
/// drawn for Corten and the four frameworks after it in `APPS`; the certificate says what
/// Remix 3 and the floor did.
const DRAWN: [(&str, &str); 3] = [
    ("Take over 1,000 server-rendered rows", "Taking over 1,000 server-rendered rows"),
    ("Memory per row", "Memory held for each row"),
    ("Dashboard: 200 prices tick", "A dashboard where 200 prices tick"),
];

/// How many of `APPS` a drawn row shows, from the first.
const SHOWN: usize = 5;

/// The floor of round browser-4, the last of `APPS`, and its row for the JavaScript an app ships.
const FLOOR: &str = "Plain JS";
const SHIPPED: &str = "JavaScript, gzip";

/// A column of round r16's three tables in which another app is ahead of Corten
/// (`docs/performance.md`, CPU and memory per request and In the browser): the column as the
/// document heads it, Corten's result and how many apps are ahead of it. These are the columns
/// the certificate has no table for; the tests hold them, and the ones `SERVED` and `PHONE`
/// carry, to every column of the round.
type Trail = (&'static str, &'static str, usize);
const PER_CPU: Trail = ("Pages per CPU-second", "21,195", 1);
const PER_MIB: Trail = ("Pages a second per MiB", "1,234", 2);
const PEAK: Trail = ("Peak memory, 64 users", "16.8 MiB", 4);
const PAINT: Trail = ("Phone: largest paint", "460 ms", 8);
const MOVED: Trail = ("Phone: client navigation", "199 ms", 1);
const DESKTOP: Trail = ("Desktop: interactive", "59 ms", 5);
const SCRIPT: Trail = ("JavaScript, gzip", "14.1 KB", 2);

/// An app ahead in one of those columns that the certificate gives a result for: the column,
/// the app and its result.
type Ahead = (&'static str, &'static str, &'static str);
const AXUM_PER_CPU: Ahead = (PER_CPU.0, "axum 0.8 + Maud 0.27", "28,300");
const AXUM_PER_MIB: Ahead = (PER_MIB.0, "axum 0.8 + Maud 0.27", "1,697");
const DROGON_PER_MIB: Ahead = (PER_MIB.0, "Drogon 1.9", "1,407");
const PHOENIX_MOVED: Ahead = (MOVED.0, "Phoenix 1.8", "138 ms");
const ASTRO_SCRIPT: Ahead = (SCRIPT.0, "Astro 7", "9.2 KB");
const LEPTOS_SCRIPT: Ahead = (SCRIPT.0, "Leptos 0.8", "7.0 KB + 305 KB WASM");

/// A result's number, whatever its unit: `1,229 B` is 1229. `None` where the app failed.
fn amount(result: &str) -> Option<f64> {
    let digits: String = result.chars().take_while(|c| !c.is_whitespace()).filter(|c| *c != ',').collect();
    digits.parse().ok()
}

/// `2401` as the documents write it: `2,401`.
fn grouped(n: u32) -> String {
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}

/// The phone's time for one app of round r16.
fn phone(app: &str) -> String {
    grouped(PHONE.iter().find(|(name, _)| *name == app).map_or(0, |&(_, ms)| ms))
}

/// One app's result in a row of round browser-4, as the document writes it.
fn result(operation: &str, app: &str) -> &'static str {
    let row = CLIENT.iter().find(|(name, _)| *name == operation);
    let at = APPS.iter().position(|name| *name == app);
    row.zip(at).map_or("", |((_, results), at)| results[at])
}

/// A row of `SERVED`: the app, then its four results.
type ServedRow = (&'static str, &'static str, &'static str, &'static str, &'static str);

/// One app's row of round r16 on the server, by the start of its name.
fn served(app: &str) -> ServedRow {
    SERVED.iter().find(|row| row.0.starts_with(app)).copied().unwrap_or(SERVED[0])
}

/// A drawn row's bars: the app, its result, and its share of the longest bar.
fn bars(operation: &str) -> Vec<(&'static str, &'static str, f64)> {
    let Some((_, results)) = CLIENT.iter().find(|(name, _)| *name == operation) else { return Vec::new() };
    let shown = &results[..SHOWN];
    let most = shown.iter().filter_map(|result| amount(result)).fold(0.0, f64::max);
    APPS.iter().zip(shown).map(|(&app, &result)| (app, result, amount(result).unwrap_or(0.0) * 100.0 / most)).collect()
}

#[component(css)]
pub fn Certificate<'a>(req: &'a Req) -> impl Render {
    let most = SERVED.iter().filter_map(|row| amount(row.1)).fold(0.0, f64::max);
    let ours = served("Corten");
    let (axum, leptos, topcoat) = (served("axum"), served("Leptos"), served("Topcoat"));
    let drawn: Vec<_> = DRAWN.iter().map(|&(operation, title)| (title, bars(operation))).collect();
    // Where Corten is among the phone's times, and how far behind the nearest and the soonest.
    let at = PHONE.iter().position(|&(app, _)| app == "Corten").unwrap_or(0);
    let (nearest, soonest) = (PHONE[at].1 - PHONE[at.saturating_sub(1)].1, PHONE[at].1 - PHONE[0].1);
    html! {
        <article id={CertificateId} class={Certificate}>
            <header class={Head}>
                <img src={req.asset(Static::LOCKUP_SVG)} alt="Corten" width="170" height="40" class={Mark}>
                <div>
                    <h2 class={Title}>"Mill test certificate"</h2>
                    <p class={Standard}>
                        "A plate of steel ships with a paper saying what was measured and how. This is Corten's: each number has its conditions, and every round's full tables are one link away."
                    </p>
                </div>
                <dl class={Heat}>
                    <div>
                        <dt>"Current release"</dt>
                        <dd>
                            match *RELEASE {
                                Some((version, date)) => {
                                    "corten-run " {version} ", " {date}
                                }
                                None => <a href={links::changelog()}>"the changelog"</a>,
                            }
                        </dd>
                    </div>
                    <div>
                        <dt>"Measured at"</dt>
                        <dd>
                            for (commit, date, groups) in runs() {
                                <span class={Tested}>
                                    {commit} " (main, " {date} ", " {groups}
                                    if groups == 1 {
                                        " group)"
                                    } else {
                                        " groups)"
                                    }
                                </span>
                            }
                        </dd>
                    </div>
                    <div>
                        <dt>"Earlier rounds"</dt>
                        <dd>
                            for (commit, version, round) in MEASURED_AT {
                                <span class={Tested}>{commit} " (corten-run " {version} ", " {round} ")"</span>
                            }
                        </dd>
                    </div>
                    <div>
                        <dt>"This sheet"</dt>
                        <dd>
                            "built from " {crate::HEAT}
                            if crate::DIRTY {
                                ", with changes not yet committed"
                            }
                        </dd>
                    </div>
                    <div>
                        <dt>"Method"</dt>
                        <dd>
                            <a href={links::results()} class={Tested}>"bench/results"</a>
                            <a href={links::performance()} class={Tested}>"docs/performance.md"</a>
                        </dd>
                    </div>
                </dl>
            </header>
            <section class={Part}>
                <h3 class={Heading}>"Nine workload groups, each against other frameworks"</h3>
                <p class={Lede}>
                    "Each group runs Corten's app and other frameworks' apps for the same workload on one host. A report compares the apps of its own run: it is an observation at that commit and host size, not a ranking of frameworks or a comparison between runs, and a failed or incomplete result is not a zero."
                </p>
                <div class={Scroll} tabindex="0" role="region" aria-label="Workload groups, latest runs">
                    <table class={(Results, Groups)} aria-label="Workload groups, latest runs">
                        <thead>
                            <tr>
                                <th scope="col">"Group, and when and where it ran"</th>
                                <th scope="col">"Corten's result"</th>
                            </tr>
                        </thead>
                        <tbody>
                            for group in &GROUPS {
                                <tr>
                                    <th scope="row">
                                        <a href={links::report(group.dir)}>{group.name}</a>
                                        <span class={Measured}>{group.measures}</span>
                                        <span class={Ran}>{group.date} ", " {group.host}</span>
                                    </th>
                                    <td>{group.corten}</td>
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
                <p class={Conditions}>
                    "Conditions. Every figure is measured, none estimated, at the commit the header names, on one DigitalOcean droplet of the size given for each group. Each report gives its host, its passes and what its figures do and do not show, and the "
                    <a href={links::results()}>"results index"</a>
                    " lists every group's run. The method is in "
                    <a href={links::performance()}>"docs/performance.md"</a>
                    "."
                </p>
            </section>
            <section class={(Part, Trails)}>
                <h3 class={Heading}>"Where Corten trails"</h3>
                <p class={Lede}>
                    {JSON_UPSTREAM} " That run predates the fix for "
                    <a href={links::json_upstream_cost()}>
                        "#3130 Corten's JSON over an HTTP upstream costs twice the CPU of its pages and trails Topcoat, Leptos and ASP.NET by up to 45%"
                    </a>
                    ". The 2026-12-13 run at " <code>"12de6b2574ff"</code>
                    " did not verify its HTTP-upstream timing (the single-process upstream lacked CPU headroom for the fastest adapters), so these figures stay at the earlier commit ("
                    <a href={links::json_upstream_unverified()}>
                        "#3253 JSON API cannot verify its HTTP-upstream timing because its single Node upstream saturates for Corten, axum + Maud and ntex"
                    </a>
                    "). " {JSON_MEMORY}
                </p>
                <p class={Lede}>
                    for (_, said) in TRAILING {
                        {said} " "
                    }
                    "The live groups ran once at each fan-out level, so their small gaps are not conclusive. Every column of every report is one link away, the ones where Corten trails included."
                </p>
            </section>
            <section class={Part}>
                <h3 class={Heading}>"Earlier rounds"</h3>
                <p class={Lede}>
                    "Two rounds from November 2026, kept as they were measured: an older marketplace workload on the server, and a client-heavy round in the browser. Both trees predate the 0.2.0 release, and neither round is compared with the groups above."
                </p>
            </section>
            <section class={Part}>
                <h4 class={Heading}>"One round, one CPU, eighteen apps we wrote"</h4>
                <p class={Lede}>
                    "A historical round, not a ranking of frameworks: Corten's maintainers wrote all eighteen apps, none has yet been reviewed in full by its framework's maintainers, and their localization work was not equal. Corten's own row is the claim. On one CPU and 1 GiB, Corten served "
                    <b>{ours.1} " pages a second"</b>
                    ", used "
                    <b>{ours.2} " of the CPU"</b>
                    " to serve 300 a second, held "
                    <b>{ours.3}</b>
                    " after its first request and was serving "
                    <b>{ours.4}</b>
                    " after it started."
                </p>
                <div class={Scroll} tabindex="0" role="region" aria-label="On the server, round r16">
                    <table class={(Results, Served)} aria-label="On the server, round r16">
                        <thead>
                            <tr>
                                <th scope="col">"App"</th>
                                <th scope="col">"Pages a second"</th>
                                <th scope="col">"CPU for 300 a second"</th>
                                <th scope="col">"Memory, first request"</th>
                                <th scope="col">"Start to first page"</th>
                            </tr>
                        </thead>
                        <tbody>
                            for (app, pages, cpu, memory, start) in SERVED {
                                <tr class={(Row, (app == "Corten").then_some(Ours))}>
                                    <th scope="row">{app}</th>
                                    <td>
                                        <div class={Rate}>
                                            <span class={Track}>
                                                <span
                                                    class={Fill}
                                                    style={SHARE.pct(amount(pages).unwrap_or(0.0) * 100.0 / most)}
                                                ></span>
                                            </span>
                                            <span class={Count}>{pages}</span>
                                        </div>
                                    </td>
                                    <td class={Result}>{cpu}</td>
                                    <td class={Result}>{memory}</td>
                                    <td class={Result}>{start}</td>
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
                <p class={Conditions}>
                    "Conditions. Round r16 (2026-11-06 to 2026-11-07, at eea6adb, one DigitalOcean c-8 droplet, Xeon Platinum 8168): an item page with a listings table, offers and a form that patches, items in memory, 64 users, requests sent uncompressed as curl sends them; a browser's request costs Corten more. Each app was set up the way its framework is run in production. \"Failed\" is an app that could not serve the fixed rate, or start, without tuning."
                </p>
            </section>
            <section class={Part}>
                <h4 class={Heading}>"A screen the browser changes"</h4>
                <p class={Lede}>
                    "Corten sends no framework to the browser, and a screen a script changes tests that: a table of rows, each app written as its js-framework-benchmark entry is. Shorter is better."
                </p>
                <div class={Panels}>
                    for (title, bars) in &drawn {
                        <figure class={Panel}>
                            <figcaption class={Measure}>{*title}</figcaption>
                            <ol class={Bars}>
                                for (app, result, share) in bars {
                                    <li class={(Bar, (*app == "Corten").then_some(Ours))}>
                                        <span class={App}>{*app}</span>
                                        <span class={Track}><span class={Fill} style={SHARE.pct(*share)}></span></span>
                                        <span class={Ms}>{*result}</span>
                                    </li>
                                }
                            </ol>
                        </figure>
                    }
                </div>
                <p class={Phone}>
                    "On a throttled phone, round r16's item page was interactive in "
                    <b>{phone("Corten")} " ms"</b>
                    ". The eighteen apps ran from "
                    {grouped(PHONE[0].1)}
                    " ms to "
                    {grouped(PHONE[PHONE.len() - 1].1)}
                    " ms, and "
                    {at}
                    " were interactive sooner."
                </p>
                <p class={Conditions}>
                    "Conditions. Round browser-4 (2026-11-11, at 3fb4b1ac, Chromium 156 on Linux, Xeon Platinum 8358). Times run from the click to the DOM being updated, and takeover from the HTML being parsed to the app marking itself ready; memory is what JavaScript holds for each row. The page draws "
                    {DRAWN.len()}
                    " of the round's "
                    {CLIENT.len()}
                    " rows, against "
                    {SHOWN - 1}
                    " of its "
                    {APPS.len() - 2}
                    " frameworks: Remix 3 was behind each of those in every row drawn, and hand-written DOM code, the floor, took "
                    {result(DRAWN[0].0, FLOOR)}
                    " and "
                    {result(DRAWN[2].0, FLOOR)}
                    " and held "
                    {result(DRAWN[1].0, FLOOR)}
                    " a row. The phone is Chromium 148 under the Lighthouse phone profile (4x CPU slowdown, 150 ms round trip, 1.6 Mbps down), median of 10 cold loads."
                </p>
            </section>
            <section class={(Part, Behind)}>
                <h4 class={Heading}>"Where Corten trailed in those rounds"</h4>
                <p class={Lede}>
                    "axum with Maud rendered more pages a second, more for each second of CPU ("
                    {AXUM_PER_CPU.2}
                    " against "
                    {PER_CPU.1}
                    "), and took less of a CPU to serve 300 of them a second ("
                    {axum.2}
                    " against "
                    {ours.2}
                    "). It, Leptos and Topcoat served their first page sooner after starting ("
                    {axum.4}
                    ", "
                    {leptos.4}
                    " and "
                    {topcoat.4}
                    " against "
                    {ours.4}
                    "). Under 64 users, "
                    {PEAK.2}
                    " apps held less memory at their peak than Corten's "
                    {PEAK.1}
                    ", and axum and Drogon served more pages a second for each MiB they held ("
                    {AXUM_PER_MIB.2}
                    " and "
                    {DROGON_PER_MIB.2}
                    " against "
                    {PER_MIB.1}
                    "). On the phone, "
                    {at}
                    " apps were interactive sooner, by "
                    {nearest}
                    " to "
                    {soonest}
                    " ms, "
                    {PAINT.2}
                    " painted the page's largest element sooner than Corten's "
                    {PAINT.1}
                    ", and Phoenix went from the home page to the item page sooner ("
                    {PHOENIX_MOVED.2}
                    " against "
                    {MOVED.1}
                    "). On a desktop, "
                    {DESKTOP.2}
                    " apps were interactive sooner than Corten's "
                    {DESKTOP.1}
                    ". Astro's item page loaded less JavaScript ("
                    {ASTRO_SCRIPT.2}
                    " against "
                    {SCRIPT.1}
                    "), and so did Leptos's beside its WebAssembly ("
                    {LEPTOS_SCRIPT.2}
                    "). On the screen the browser changes, Solid was faster on the first click after takeover and at creating rows, and shipped less JavaScript ("
                    {result(SHIPPED, "Solid 1.9")}
                    " against Corten's "
                    {result(SHIPPED, "Corten")}
                    ": the runtime, its views module and the screen's handlers), and Solid and Svelte were faster at updating every 10th row. Takeover has moved between runs: round browser-2 measured 29.5 ms, and reruns of that step 4.9, 20.7 and 6.3 ms. "
                    <a href={crate::links::performance()}>"Every row of every round, and the method"</a>
                    "."
                </p>
            </section>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERFORMANCE: &str = include_str!("../../../docs/performance.md");
    const README: &str = include_str!("../../../README.md");

    /// The page's own source, without these tests: what a test looks for in it is in the page.
    fn page() -> &'static str {
        include_str!("cert.rs").split_once("#[cfg(test)]").expect("the tests come last").0
    }

    const RESULTS: &str = include_str!("../../../bench/results/README.md");

    /// A group's published report, by its directory.
    fn report(dir: &str) -> &'static str {
        match dir {
            "catalog-page" => include_str!("../../../bench/results/catalog-page/report.md"),
            "localized-marketplace" => include_str!("../../../bench/results/localized-marketplace/report.md"),
            "hardening" => include_str!("../../../bench/results/hardening/report.md"),
            "json-api" => include_str!("../../../bench/results/json-api/report.md"),
            "mixed-production" => include_str!("../../../bench/results/mixed-production/report.md"),
            "fullstack-browser" => include_str!("../../../bench/results/fullstack-browser/report.md"),
            "client-heavy" => include_str!("../../../bench/results/client-heavy/report.md"),
            "live-delivery" => include_str!("../../../bench/results/live-delivery/report.md"),
            "recoverable-live" => include_str!("../../../bench/results/recoverable-live/report.md"),
            _ => panic!("no report is read for {dir}"),
        }
    }

    /// The certificate lists every group of the results index, in its order, with the index's
    /// commit, day and description, and each group's report says the same commit, day and host.
    #[test]
    fn the_groups_are_the_results_index() {
        let index: Vec<Vec<String>> = RESULTS
            .lines()
            .skip_while(|line| !line.starts_with("<!-- Group index -->"))
            .take_while(|line| !line.starts_with("<!-- End group index -->"))
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Group |"))
            .map(cells)
            .collect();
        assert_eq!(index.len(), GROUPS.len(), "a group was added to or left out of the results index");
        for (group, row) in GROUPS.iter().zip(&index) {
            assert_eq!(
                (row[0].as_str(), row[1].as_str(), row[2].as_str(), row[3].as_str()),
                (group.dir, group.measures, format!("`{}`", group.commit).as_str(), group.date),
                "{}",
                group.name
            );
            let report = report(group.dir);
            assert!(report.contains(&format!("Measured commit: `{}", group.commit)), "{}: commit", group.name);
            assert!(report.contains(&format!("Host: `{}`", group.host)), "{}: host", group.name);
            assert!(report.contains(&format!("Started (UTC): {}T", group.date)), "{}: date", group.name);
            assert!(links::report(group.dir).to_string().ends_with(&format!("/bench/results/{}/report.md", group.dir)));
        }
        // The header's runs are the groups': a commit and day each, and every group counted.
        assert_eq!(runs().iter().map(|run| run.2).sum::<usize>(), GROUPS.len());
    }

    /// The numbers written in `text`, as written: `41,451`, `9.9`, the `95` of `p95`.
    fn numbers(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut found = Vec::new();
        let mut number = String::new();
        for (at, &c) in chars.iter().enumerate() {
            let joins = (c == ',' || c == '.')
                && !number.is_empty()
                && chars.get(at + 1).is_some_and(char::is_ascii_digit)
                && !(c == ',' && chars.get(at + 1..at + 4).is_none_or(|next| !next.iter().all(char::is_ascii_digit)));
            if c.is_ascii_digit() || joins {
                number.push(c);
            } else if !number.is_empty() {
                found.push(std::mem::take(&mut number));
            }
        }
        if !number.is_empty() {
            found.push(number);
        }
        found
    }

    /// Whether a report has a number that `said` is, rounded as it is written.
    fn reported(report: &str, said: &str) -> bool {
        let decimals = said.split_once('.').map_or(0, |(_, after)| after.len()) as i32;
        let scale = 10f64.powi(decimals);
        let Ok(want) = said.replace(',', "").parse::<f64>() else { return false };
        report
            .replace(',', "")
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .filter_map(|token| token.trim_matches('.').parse::<f64>().ok())
            .any(|number| (number * scale).round() == (want * scale).round())
    }

    /// No number the certificate says of a group is one its report does not have.
    #[test]
    fn every_number_said_of_a_group_is_in_its_report() {
        let said = GROUPS
            .iter()
            .map(|group| (group.dir, group.corten))
            .chain(TRAILING)
            .chain([("json-api", JSON_UPSTREAM), ("json-api", JSON_MEMORY)]);
        for (dir, text) in said {
            for number in numbers(text) {
                assert!(reported(report(dir), &number), "{dir}'s report has no {number}: {text}");
            }
        }
        assert_eq!(numbers("p95 27.5 ms, 41,451 a second, 12/12 cells, catalog-v1."), ["95", "27.5", "41,451", "12", "12", "1"]);
        assert!(reported("| 41,451 [39,693, 42,933] | 3996.6855 |", "3,997") && !reported("| 41,451 |", "41,452"));
        // What the far side says against axum is the Catalog Page's two rows.
        let catalog = &GROUPS[0];
        assert_eq!(catalog.dir, "catalog-page");
        let against =
            format!("Corten served {} requests a second from memory at 64 users against axum with Maud's {}", "41,451", "36,059");
        assert!(catalog.corten.contains("41,451") && catalog.corten.contains("36,059"));
        assert!(flat(include_str!("after.rs")).contains(&against), "after.rs does not say {against}");
    }

    /// A text with each run of white space made one space.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The rows of a report's tables whose first cell is `app`.
    fn rows_of<'a>(report: &'a str, app: &'a str) -> impl Iterator<Item = Vec<String>> + 'a {
        report.lines().filter(|line| line.starts_with('|')).map(cells).filter(move |row| row[0] == app)
    }

    /// A cell's first number: `3996.68 [3944.53, 4050.54]` is 3996.68.
    fn first(cell: &str) -> f64 {
        cell.split_whitespace().next().and_then(|n| n.replace(',', "").parse().ok()).unwrap_or(f64::NAN)
    }

    /// Who is ahead of Corten where the certificate says Corten trails, worked out from the reports.
    #[test]
    fn where_corten_trails_now_is_the_reports() {
        // JSON API over its HTTP upstream: the apps of verified rows with more requests a second.
        let json = report("json-api");
        let apps = ["aspnet", "express", "spring", "axum-maud", "drogon", "gin", "aspnet-aot", "ntex", "fastapi"];
        let over_upstream = |payload: &str| {
            let rate = |app: &str| {
                rows_of(json, app)
                    .find(|row| row[1] == format!("{payload} / api") && !row[4].contains("unverified"))
                    .map(|row| first(&row[4]))
            };
            let ours = rate("corten").expect("Corten's row");
            let mut ahead: Vec<(f64, &str)> =
                apps.iter().filter_map(|&app| Some((rate(app)?, app))).filter(|&(other, _)| other > ours).collect();
            ahead.sort_by(|a, b| b.0.total_cmp(&a.0));
            (ours.round(), ahead.len(), ahead[0].1, ahead[0].0.round())
        };
        assert_eq!(over_upstream("catalog-v1"), (3997.0, 5, "aspnet", 7854.0));
        assert_eq!(over_upstream("marketplace-v2"), (3557.0, 3, "aspnet", 5062.0));
        assert!(JSON_UPSTREAM.contains("five apps") && JSON_UPSTREAM.contains("three served"));

        // A column of a live group's table, and the apps lower than Corten in it.
        fn lower(report: &str, column: &str) -> Vec<String> {
            let heads = cells(report.lines().find(|line| line.starts_with("| Adapter |")).expect("the table"));
            let at = heads.iter().position(|head| head == column).unwrap_or_else(|| panic!("no column {column}"));
            let rows: Vec<Vec<String>> =
                report.lines().filter(|line| line.starts_with("| ") && !line.starts_with("| Adapter")).map(cells).collect();
            let ours = first(&rows.iter().find(|row| row[0] == "corten").expect("Corten's row")[at]);
            rows.iter().filter(|row| first(&row[at]) < ours).map(|row| row[0].clone()).collect()
        }
        let recoverable = report("recoverable-live");
        assert_eq!(lower(recoverable, "Disconnect recovery ms"), ["phoenix", "aspnet", "leptos"]);
        for clients in ["1 client", "2 clients", "4 clients"] {
            let ahead = lower(recoverable, &format!("p95 ms ({clients})"));
            assert!(ahead.contains(&"aspnet".into()) && ahead.contains(&"leptos".into()), "{clients}: {ahead:?}");
        }
        let delivery = report("live-delivery");
        assert_eq!(lower(delivery, "p95 ms (4 clients)"), ["gin", "leptos"]);
        assert_eq!(lower(delivery, "Current MiB"), ["gin"]);
    }

    /// The sheet names the newest release the changelog records.
    #[test]
    fn the_release_is_the_changelogs_newest() {
        let (version, date) = RELEASE.expect("CHANGELOG.md records a release");
        let heading = format!("## {version} ({date})");
        let first = CHANGELOG.lines().find(|line| line.starts_with("## ") && line.contains(" (")).expect("a release");
        assert_eq!(first, heading);
        assert!(date.len() == 10 && date.as_bytes()[4] == b'-', "{date}");
    }

    /// Whether Corten is behind a framework in this row. The last column is the floor,
    /// hand-written code, which no framework is expected to beat.
    fn behind(results: &[&str; 7]) -> bool {
        results[1..6].iter().any(|other| amount(other) < amount(results[0]))
    }

    /// A table row's cells, without the bold the document gives Corten's.
    fn cells(line: &str) -> Vec<String> {
        line.trim_matches('|').split('|').map(|cell| cell.trim().replace("**", "")).collect()
    }

    #[test]
    fn the_readmes_table_is_the_readmes() {
        for (what, result) in MEASURED {
            assert!(README.contains(&format!("| {what} | {result} |")), "the README has no row: {what} | {result}");
        }
    }

    /// The document has three tables with a row an app: on the server, CPU and memory, and in
    /// the browser, in that order.
    #[test]
    fn the_server_table_is_the_rounds() {
        let most_first: Vec<f64> = SERVED.iter().filter_map(|row| amount(row.1)).collect();
        assert!(most_first.windows(2).all(|pair| pair[0] >= pair[1]), "most pages first");
        for (app, pages, cpu, memory, start) in SERVED {
            let rows: Vec<Vec<String>> = PERFORMANCE.lines().map(cells).filter(|row| row[0] == app).collect();
            assert_eq!(rows.len(), 3, "{app} has a row in three tables");
            assert_eq!(
                (rows[0][1].as_str(), rows[0][4].as_str(), rows[0][5].as_str()),
                (pages, start, memory),
                "{app}, on the server"
            );
            assert_eq!(rows[1][2], cpu, "{app}, CPU and memory");
        }
    }

    #[test]
    fn the_phone_times_are_the_rounds() {
        for (app, ms) in PHONE {
            let row = if app == "Corten" {
                format!("| **Corten** | **{} ms** |", grouped(ms))
            } else {
                format!("| {app} | {} ms |", grouped(ms))
            };
            assert!(PERFORMANCE.contains(&row), "docs/performance.md has no row: {row}");
        }
        assert!(PHONE.windows(2).all(|pair| pair[0].1 <= pair[1].1), "fastest first");
        // The rows are the document's column, each app once and in its order.
        let (_, rows) = table(TABLES[2]);
        let documents: Vec<(String, String)> = rows.iter().map(|row| (row[0].clone(), row[1].clone())).collect();
        let these: Vec<(String, String)> =
            PHONE.iter().map(|&(app, ms)| (app.to_string(), format!("{} ms", grouped(ms)))).collect();
        assert_eq!(these, documents);
        // What the certificate says of the phone is counted from these rows: the apps ahead.
        let ours = PHONE.iter().position(|&(app, _)| app == "Corten").expect("Corten is in the round");
        assert_eq!(
            (ours, format!("{} ms", phone("Corten"))),
            (trail("Phone: interactive").2, trail("Phone: interactive").1.to_string())
        );
    }

    #[test]
    fn the_client_table_is_every_row_of_the_rounds() {
        let table: Vec<&str> = PERFORMANCE
            .lines()
            .skip_while(|line| !line.starts_with("| | **Corten (views)** |"))
            .skip(2)
            .take_while(|line| line.starts_with('|'))
            .collect();
        assert_eq!(table.len(), CLIENT.len(), "a row was added to or left out of the document's table");
        for ((operation, [corten, others @ ..]), line) in CLIENT.iter().zip(table) {
            let row = format!("| {operation} | **{corten}** | {} |", others.join(" | "));
            assert_eq!(line, row);
        }
    }

    /// The rows drawn are the round's, Corten leads each, and Remix 3, which they leave out, is
    /// behind every app they show, as the certificate says.
    #[test]
    fn the_rows_drawn_are_as_the_certificate_says() {
        for (operation, _) in DRAWN {
            let (_, results) = CLIENT.iter().find(|(name, _)| *name == operation).expect("a row of the round");
            assert!(!behind(results), "{operation}: Corten trails a framework");
            assert!(results[1..SHOWN].iter().all(|shown| amount(shown) < amount(results[5])), "{operation}: Remix 3");
            assert_eq!(bars(operation).len(), SHOWN);
        }
    }

    /// Every column of the round's three tables in which another app is ahead of Corten, in
    /// the document's order. Four are written out here because the page reads them from
    /// `SERVED` and `PHONE`, which the tests below hold to these.
    const TRAILS: [Trail; 11] = [
        ("Pages/s, no database", "20,705", 1),
        ("Process start to first page", "8.6 ms", 3),
        PER_CPU,
        ("CPU for 300 pages a second", "4.2%", 1),
        PER_MIB,
        PEAK,
        ("Phone: interactive", "468 ms", 4),
        PAINT,
        MOVED,
        DESKTOP,
        SCRIPT,
    ];

    /// Every app ahead that the certificate gives a result for beyond its tables.
    const NAMED: [Ahead; 6] = [AXUM_PER_CPU, AXUM_PER_MIB, DROGON_PER_MIB, PHOENIX_MOVED, ASTRO_SCRIPT, LEPTOS_SCRIPT];

    /// One column of `TRAILS`, which it must be.
    fn trail(column: &str) -> Trail {
        *TRAILS.iter().find(|trail| trail.0 == column).unwrap_or_else(|| panic!("{column} is no column of TRAILS"))
    }

    /// The round's three tables with a row an app, by their first two columns, and for each of
    /// their columns whether more is better or less is.
    const TABLES: [&str; 3] = ["| | Pages/s, no database |", "| | Pages per CPU-second |", "| | Phone: interactive |"];
    const MORE_IS_BETTER: [&str; 5] =
        ["Pages/s, no database", "JSON/s, no database", "Pages/s, item API", "Pages per CPU-second", "Pages a second per MiB"];
    const LESS_IS_BETTER: [&str; 11] = [
        "Process start to first page",
        "Memory after first request",
        "CPU for 300 pages a second",
        "Peak memory, 64 users",
        "Phone: interactive",
        "Phone: largest paint",
        "Phone: client navigation",
        "Desktop: interactive",
        "Desktop: client navigation",
        "JS heap",
        "JavaScript, gzip",
    ];

    /// A cell's measure: its first number and its unit, a time in seconds given in
    /// milliseconds. `None` where the app failed.
    fn measure(cell: &str) -> Option<(f64, &str)> {
        let mut words = cell.split(' ');
        let first = words.next()?.trim_end_matches(',');
        let number: f64 = first.trim_end_matches('%').replace(',', "").parse().ok()?;
        if first.ends_with('%') {
            return Some((number, "%"));
        }
        Some(match words.next() {
            Some("s") => (number * 1000.0, "ms"),
            unit => (number, unit.unwrap_or("")),
        })
    }

    /// One of the round's tables: its column heads, and a row of cells for each app.
    fn table(starts: &str) -> (Vec<String>, Vec<Vec<String>>) {
        let mut lines = PERFORMANCE.lines().skip_while(|line| !line.starts_with(starts));
        let heads = cells(lines.next().unwrap_or_else(|| panic!("docs/performance.md has no table: {starts}")));
        let rows: Vec<Vec<String>> = lines.skip(1).take_while(|line| line.starts_with('|')).map(cells).collect();
        assert_eq!(rows.len(), 18, "every app of the round");
        (heads, rows)
    }

    /// The apps ahead of Corten in one column, and Corten's own cell.
    fn ahead_in(heads: &[String], rows: &[Vec<String>], column: usize) -> (Vec<String>, String) {
        let head = heads[column].as_str();
        let more = MORE_IS_BETTER.contains(&head);
        assert!(more != LESS_IS_BETTER.contains(&head), "{head}: say whether more is better in this column, or less");
        let ours = rows.iter().find(|row| row[0] == "Corten").expect("Corten's row")[column].clone();
        let (mine, unit) = measure(&ours).expect("Corten's result is a number");
        let mut ahead = Vec::new();
        for row in rows {
            let Some((other, its)) = measure(&row[column]) else {
                // Only an app that failed has no number to compare.
                assert!(row[column].starts_with("failed"), "{head}: {} has no number: {}", row[0], row[column]);
                continue;
            };
            assert_eq!(its, unit, "{head}: {} is in another unit than Corten's {ours}", row[0]);
            let leads = if more { other > mine } else { other < mine };
            if leads {
                ahead.push(row[0].clone());
            }
        }
        (ahead, ours)
    }

    /// `TRAILS` is every column of the round's three tables where another app is ahead of
    /// Corten, with Corten's result and the number ahead: a result that moves an app ahead
    /// fails here until `TRAILS` has it, which is when to say it in the paragraph, and so does a
    /// column the document gains, until it is said which way is better in it.
    #[test]
    fn where_others_lead_is_every_column_of_the_rounds() {
        let mut found = Vec::new();
        for starts in TABLES {
            let (heads, rows) = table(starts);
            for column in 1..heads.len() {
                let (ahead, ours) = ahead_in(&heads, &rows, column);
                if !ahead.is_empty() {
                    found.push((heads[column].clone(), ours, ahead.len()));
                }
            }
        }
        let said: Vec<(String, String, usize)> =
            TRAILS.iter().map(|&(column, ours, ahead)| (column.to_string(), ours.to_string(), ahead)).collect();
        assert_eq!(found, said);
        // The paragraph writes each of these counts as more than one app.
        let phone = PHONE.iter().position(|&(app, _)| app == "Corten").expect("Corten is in the round");
        assert!([PEAK.2, PAINT.2, DESKTOP.2, phone].iter().all(|ahead| *ahead > 1));
    }

    /// Each result the certificate gives for an app ahead is the document's, and where it names
    /// the apps ahead in a column it names every one.
    #[test]
    fn the_apps_named_ahead_are_the_documents() {
        for starts in TABLES {
            let (heads, rows) = table(starts);
            for column in 1..heads.len() {
                let (ahead, _) = ahead_in(&heads, &rows, column);
                let named: Vec<_> = NAMED.iter().filter(|row| row.0 == heads[column]).collect();
                for (_, app, result) in &named {
                    let row = rows.iter().find(|row| row[0] == *app).unwrap_or_else(|| panic!("no row for {app}"));
                    assert_eq!(row[column], *result, "{app}, {}", heads[column]);
                    assert!(ahead.iter().any(|name| name == app), "{app} is not ahead in {}", heads[column]);
                }
                assert!(named.is_empty() || named.len() == ahead.len(), "{}: {ahead:?} are ahead", heads[column]);
            }
        }
        // Every column of `NAMED` is one of the round's, and one where others lead.
        assert!(NAMED.iter().all(|named| trail(named.0).2 > 0));
        // The paragraph names these by name: they are who is ahead there.
        fn names(column: &str) -> Vec<&'static str> {
            NAMED.iter().filter(|row| row.0 == column).map(|row| row.1).collect()
        }
        assert_eq!(names("Pages per CPU-second"), ["axum 0.8 + Maud 0.27"]);
        assert_eq!(names("Pages a second per MiB"), ["axum 0.8 + Maud 0.27", "Drogon 1.9"]);
        assert_eq!(names("Phone: client navigation"), ["Phoenix 1.8"]);
        assert_eq!(names("JavaScript, gzip"), ["Astro 7", "Leptos 0.8"]);
    }

    #[test]
    fn where_corten_trails_is_what_the_certificate_says() {
        let trailing: Vec<&str> = CLIENT.iter().filter(|(_, results)| behind(results)).map(|&(operation, _)| operation).collect();
        assert_eq!(
            trailing,
            [
                "First click on a taken-over row",
                "Update every 10th of 1,000",
                "Create 1,000 rows",
                "Create 10,000 rows",
                "JavaScript, gzip"
            ]
        );
        assert_eq!(SERVED[0].0, "axum 0.8 + Maud 0.27");
        assert_eq!(SERVED[1].0, "Corten");
        // On the server, the apps named are every one that took less CPU for the same pages or
        // served its first page sooner, and none held less memory after its first request.
        let ours = served("Corten");
        // `TRAILS` writes Corten's result out in three columns the page reads from this row.
        assert_eq!(
            (trail("Pages/s, no database").1, trail("CPU for 300 pages a second").1, trail("Process start to first page").1),
            (ours.1, ours.2, ours.4)
        );
        let percent = |cell: &str| cell.split_once('%').and_then(|(share, _)| share.parse::<f64>().ok());
        let millis = |cell: &str| {
            let (number, unit) = cell.split_once(' ')?;
            Some(number.parse::<f64>().ok()? * if unit == "s" { 1000.0 } else { 1.0 })
        };
        fn ahead(better: impl Fn(&ServedRow) -> bool) -> Vec<&'static str> {
            SERVED.iter().filter(|row| better(row)).map(|row| row.0).collect()
        }
        assert_eq!(ahead(|row| percent(row.2).is_some_and(|share| Some(share) < percent(ours.2))), [served("axum").0]);
        assert_eq!(
            ahead(|row| millis(row.4).is_some_and(|start| Some(start) < millis(ours.4))),
            [served("axum").0, served("Topcoat").0, served("Leptos").0]
        );
        // The sentence gives the three start times from the soonest.
        assert!(
            millis(served("axum").4) < millis(served("Leptos").4) && millis(served("Leptos").4) < millis(served("Topcoat").4)
        );
        assert!(ahead(|row| amount(row.3).is_some_and(|held| Some(held) < amount(ours.3))).is_empty());
        // What the far side says of axum is these two rows.
        let against = format!("{} against Corten's {}", SERVED[0].1, SERVED[1].1);
        assert!(include_str!("after.rs").contains(&against), "after.rs does not say {against}");
    }

    /// What the conditions count: the rows drawn of the round's, against how many of its
    /// frameworks, and the floor's results and the JavaScript shipped, which the text draws.
    #[test]
    fn the_conditions_count_what_is_drawn() {
        // Corten and the floor are not frameworks it is drawn against.
        assert_eq!((DRAWN.len(), CLIENT.len(), SHOWN - 1, APPS.len() - 2), (3, 12, 4, 5));
        assert_eq!(APPS.last(), Some(&FLOOR));
        assert_eq!(
            [result(DRAWN[0].0, FLOOR), result(DRAWN[2].0, FLOOR), result(DRAWN[1].0, FLOOR)],
            ["1.1 ms", "0.3 ms", "166 B"]
        );
        assert_eq!((result(SHIPPED, "Solid 1.9"), result(SHIPPED, "Corten")), ("6.8 KB", "17.9 KB"));
        assert_eq!(SERVED.len(), 18);
        assert!(page().contains("One round, one CPU, eighteen apps we wrote"));
    }
}
