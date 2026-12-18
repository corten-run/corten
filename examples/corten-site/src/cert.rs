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

/// The newest release `CHANGELOG.md` records, and the date its notes give it: its first heading
/// written `## 0.3.2 (2026-12-09)`. Read from the file, so the site names a new release at its
/// next deploy after the notes are recorded on `main`.
pub static RELEASE: LazyLock<Option<(&'static str, &'static str)>> = LazyLock::new(|| {
    CHANGELOG.lines().find_map(|line| {
        let (version, date) = line.strip_prefix("## ")?.split_once(" (")?;
        let date = date.strip_suffix(')')?;
        let numbered = version.split('.').count() == 3
            && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        numbered.then_some((version, date))
    })
});

/// A workload group of `bench/results/`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Workload {
    CatalogPage,
    LocalizedMarketplace,
    Hardening,
    JsonApi,
    MixedProduction,
    FullstackBrowser,
    ClientHeavy,
    LiveDelivery,
    RecoverableLive,
}

/// Where and when a group's latest run was: what the group measures, the commit it measured and
/// the day it started (UTC), as the results index lists them, and the size of its host, as its
/// report gives it. The tests hold each to those files.
#[derive(Clone, Copy)]
pub struct Run {
    pub measures: &'static str,
    pub commit: &'static str,
    pub date: &'static str,
    pub host: &'static str,
}

/// One workload group: its name, its latest run and Corten's result in it, the README's words
/// for it. Each number in the result is its report's, measured, none estimated, and the tests
/// below hold them to it, and every other claim of the page about the group to the report.
pub struct Group {
    pub workload: Workload,
    pub name: &'static str,
    pub run: Run,
    pub corten: &'static str,
}

/// The run most groups' latest results come from.
const SHARED_RUN: Run = Run { measures: "", commit: "12de6b2574ff", date: "2026-12-13", host: "c-8" };

/// The nightly run the speed groups' latest results come from.
const NIGHTLY_RUN: Run = Run { measures: "", commit: "57a2267bc726", date: "2026-12-17", host: "c-8" };

/// Every group of the results index, in its order. A group republished in `bench/results/`
/// fails the tests until its run here is the index's, which is the one edit a republish whose
/// numbers did not change needs.
pub const GROUPS: [Group; 9] = [
    Group {
        workload: Workload::CatalogPage,
        name: "Catalog Page",
        run: Run { measures: "Lean HTML rendering from memory and an HTTP upstream", host: "c-32", ..NIGHTLY_RUN },
        corten: "At 64 users, 39,218 successful requests a second from memory and 11,765 over HTTP, ahead of axum + Maud's 33,140 and 10,538. FastAPI timed out at 256 users this run, so the report is incomplete.",
    },
    Group {
        workload: Workload::LocalizedMarketplace,
        name: "Localized Marketplace",
        run: Run { measures: "Localized HTML and neutral JSON under production load", ..NIGHTLY_RUN },
        corten: "At 64 users with a browser's Accept-Encoding, the highest median requests a second in all four cases: HTML from memory 10,692 against Topcoat's 2,096, HTML over HTTP 4,166 against Topcoat's 1,563, JSON from memory 20,866 against ASP.NET's 6,363, JSON over HTTP 6,819 against ASP.NET's 3,111. The report marks other adapters' failed fixed-rate and 256-user profiles.",
    },
    Group {
        workload: Workload::Hardening,
        name: "Hardening",
        run: Run { measures: "Bounded HTTP resilience, directly and through a deployed edge", ..SHARED_RUN },
        corten: "Qualified, 12/12 cells observed. The matrix observed 108/108 cells, with production gaps for Spring.",
    },
    Group {
        workload: Workload::JsonApi,
        name: "JSON API",
        run: Run { measures: "JSON API throughput, request latency, and server cost", host: "c-32", ..NIGHTLY_RUN },
        corten: "At 64 users, the highest requests a second in all four cases: from memory, catalog-v1 55,563 requests a second against ntex's 52,305 and marketplace-v2 45,707 against ntex's 36,501; over an HTTP upstream, catalog-v1 19,837 against axum + Maud's 17,512 and marketplace-v2 13,385 against axum + Maud's 10,558. FastAPI recorded one failed request in catalog-v1 over HTTP and two in marketplace-v2 over HTTP across the loads.",
    },
    Group {
        workload: Workload::MixedProduction,
        name: "Mixed Production",
        run: Run { measures: "Mixed production journeys and steady operation rates", ..SHARED_RUN },
        corten: "53/53 functional checks; all nine adapters passed them, and the group passed its functional gate. Its load-paced rates are not throughput comparisons.",
    },
    Group {
        workload: Workload::FullstackBrowser,
        name: "Fullstack Browser",
        run: Run { measures: "Native Marketplace journeys across browser profiles", ..SHARED_RUN },
        corten: "24/24 cases. The group captured 228/240 and did not qualify because Leptos's 12 JavaScript cases failed.",
    },
    Group {
        workload: Workload::ClientHeavy,
        name: "Client Heavy",
        run: Run { measures: "Mounting and updating interactive browser screens", ..NIGHTLY_RUN },
        corten: "The lowest diagnostic median for mount-ready time (29.0 ms against React's 35.4 ms); Solid created 1000 rows in 53.6 ms against Corten's 54.2 ms. Three samples per adapter, not a ranking.",
    },
    Group {
        workload: Workload::LiveDelivery,
        name: "Live Delivery",
        run: Run { measures: "Delivery and slow-reader behavior with bounded browser fan-out", ..NIGHTLY_RUN },
        corten: "At four clients, the second-smallest container memory sample (8.9 MiB against Gin's 7.2 MiB); p95 34.9 ms against Gin's 21.2 ms. One run per fan-out level, so small gaps are not conclusive.",
    },
    Group {
        workload: Workload::RecoverableLive,
        name: "Recoverable Live",
        run: Run { measures: "Reconnect, replay, and snapshot recovery plus bounded fan-out", ..NIGHTLY_RUN },
        corten: "6/6 journeys passed, each required recovery within 10 seconds, and at four clients the smallest container memory sample (5.0 MiB against Leptos's 8.2 MiB). One run per fan-out level.",
    },
];

/// The runs the groups' results come from, as the sheet's header lists them: each commit, the
/// day it ran and how many groups it measured, in the order the groups first name them.
pub fn runs() -> Vec<(&'static str, &'static str, usize)> {
    let mut runs: Vec<(&str, &str, usize)> = Vec::new();
    for group in &GROUPS {
        let run = group.run;
        match runs.iter_mut().find(|counted| counted.0 == run.commit && counted.1 == run.date) {
            Some(counted) => counted.2 += 1,
            None => runs.push((run.commit, run.date, 1)),
        }
    }
    runs
}

/// Where Corten trails in a group's latest run, which the certificate says with the issues behind
/// it: the group, what the certificate says, and every column of the
/// report's tables in which another app did better than Corten. A test works the columns out
/// from the report, so a run that moves an app ahead of Corten fails it until it is said here.
pub const TRAILING: [(Workload, &str, Behind); 5] = [
    (
        Workload::RecoverableLive,
        "In Recoverable Live, ASP.NET, Leptos and Topcoat had a lower p95 at one client (26.0, 26.3 and 29.8 ms against Corten's 36.0), and Phoenix, ASP.NET, Leptos and Topcoat at two (31.2, 30.3, 27.2 and 34.6 ms against 35.8).",
        &[
            (
                "",
                "p95 ms (1 client)",
                "ASP.NET, Leptos and Topcoat had a lower p95 at one client",
                &["aspnet", "leptos", "topcoat"],
            ),
            (
                "",
                "p95 ms (2 clients)",
                "Phoenix, ASP.NET, Leptos and Topcoat at two",
                &["phoenix", "aspnet", "leptos", "topcoat"],
            ),
        ],
    ),
    (
        Workload::LiveDelivery,
        "In Live Delivery, ASP.NET, Phoenix, Gin and Drogon had a lower p95 at one client (30.2, 31.5, 21.1 and 23.0 ms against Corten's 32.3), and ASP.NET, Gin, Drogon and Leptos at four (23.9, 21.2, 33.6 and 30.6 ms against 34.9). At four clients, Leptos used less CPU time (52.1 ms against 53.6) and Gin used less memory (7.2 MiB against 8.9).",
        &[
            (
                "",
                "p95 ms (1 client)",
                "ASP.NET, Phoenix, Gin and Drogon had a lower p95 at one client",
                &["aspnet", "phoenix", "gin", "drogon"],
            ),
            ("", "p95 ms (4 clients)", "ASP.NET, Gin, Drogon and Leptos at four", &["aspnet", "gin", "drogon", "leptos"]),
            ("", "CPU ms", "Leptos used less CPU time", &["leptos"]),
            ("", "Current MiB", "Gin used less memory", &["gin"]),
        ],
    ),
    (
        Workload::JsonApi,
        "In JSON API's catalog-v1 from memory, axum + Maud and ntex had a lower p95 (1.29 and 1.61 ms against Corten's 1.69), and marketplace-v2 from memory, axum + Maud had a lower p95 (1.84 ms against 2.18).",
        &[
            ("catalog-v1 / fixture", "p95 ms", "axum + Maud and ntex had a lower p95", &["axum-maud", "ntex"]),
            ("marketplace-v2 / fixture", "p95 ms", "axum + Maud had a lower p95", &["axum-maud"]),
        ],
    ),
    (
        Workload::LocalizedMarketplace,
        "In Localized Marketplace, Corten trailed by up to 8 ms from container start to the first 200 with identity encoding. Topcoat served HTML sooner over HTTP (183 ms against Corten's 186). The successful request itself took less time for HTML from memory with Topcoat, Leptos, Gin and Drogon, for HTML over HTTP with Topcoat, Leptos and Drogon, and for JSON from memory with Topcoat, Leptos, Gin and Drogon. Leptos served JSON over HTTP sooner from container start (180 ms against 188), and Topcoat and Drogon had a lower successful request time (13.52 and 13.84 ms against 14.04). At a fixed 150 requests a second, Next.js, ASP.NET, Topcoat, Leptos, Gin and Drogon recorded 150.01 against Corten's 150.00 from memory, and Next.js, Topcoat, Leptos, Gin and Drogon recorded 150.01 against Corten's 150.00 over HTTP.",
        &[
            (
                "Rotating pages (en-US/fr-FR/de-DE) / Memory source · Identity offer / Cold start",
                "Successful request ms",
                "for HTML from memory with Topcoat, Leptos, Gin and Drogon",
                &["topcoat", "leptos", "gin", "drogon"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / Memory source · Browser offer / Fixed 150 req/s",
                "req/s",
                "Next.js, ASP.NET, Topcoat, Leptos, Gin and Drogon recorded 150.01",
                &["nextjs", "aspnet", "topcoat", "leptos", "gin", "drogon"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / HTTP source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Topcoat served HTML sooner over HTTP",
                &["topcoat"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / HTTP source · Identity offer / Cold start",
                "Successful request ms",
                "for HTML over HTTP with Topcoat, Leptos and Drogon",
                &["topcoat", "leptos", "drogon"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / HTTP source · Browser offer / Fixed 150 req/s",
                "req/s",
                "Next.js, Topcoat, Leptos, Gin and Drogon recorded 150.01",
                &["nextjs", "topcoat", "leptos", "gin", "drogon"],
            ),
            (
                "Locale-neutral JSON / Memory source · Identity offer / Cold start",
                "Successful request ms",
                "for JSON from memory with Topcoat, Leptos, Gin and Drogon",
                &["topcoat", "leptos", "gin", "drogon"],
            ),
            (
                "Locale-neutral JSON / HTTP source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Leptos served JSON over HTTP sooner",
                &["leptos"],
            ),
            (
                "Locale-neutral JSON / HTTP source · Identity offer / Cold start",
                "Successful request ms",
                "Topcoat and Drogon had a lower successful request time",
                &["topcoat", "drogon"],
            ),
        ],
    ),
    (
        Workload::ClientHeavy,
        "In Client Heavy, Solid created 1000 rows in 53.6 ms against Corten's 54.2.",
        &[("", "Create 1000 rows (ms)", "Solid created 1000 rows", &["solid"])],
    ),
];

/// The columns of a report's tables in which another app did better than Corten: the table's
/// `###` heading (empty for a table under none) or JSON API case, the column, the words of the
/// certificate's sentence that say it, and those apps in the table's order.
pub type Behind = &'static [(&'static str, &'static str, &'static str, &'static [&'static str])];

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

/// Every certificate value that is written into the page, kept together so a prose check can
/// distinguish measured data from a number typed into a sentence. This file's tests hold each of
/// them to its source: a group's name, run and what it says of Corten to `bench/results`, the
/// rounds' tables to `docs/performance.md`. Only `held.rs`'s test reads it;
/// it is not behind `cfg(test)` because `page()` below reads this file up to the first one.
#[allow(dead_code)]
pub(crate) fn number_data() -> Vec<&'static str> {
    let mut data = Vec::new();
    for group in &GROUPS {
        data.extend([group.name, group.run.measures, group.run.commit, group.run.date, group.run.host, group.corten]);
    }
    for (_, said, columns) in &TRAILING {
        data.push(*said);
        for (case, column, words, apps) in columns.iter().copied() {
            data.extend([case, column]);
            data.extend([words]);
            data.extend(apps.iter().copied());
        }
    }
    data.extend(MEASURED.iter().flat_map(|&(what, result)| [what, result]));
    data.extend(SERVED.iter().flat_map(|&(app, pages, cpu, memory, start)| [app, pages, cpu, memory, start]));
    data.extend(PHONE.iter().map(|(app, _)| *app));
    data.extend(CLIENT.iter().flat_map(|(operation, results)| std::iter::once(*operation).chain(results.iter().copied())));
    data.extend(DRAWN.iter().flat_map(|&(operation, title)| [operation, title]));
    data.extend([FLOOR, SHIPPED, PER_CPU.0, PER_CPU.1, PER_MIB.0, PER_MIB.1, PEAK.0, PEAK.1, PAINT.0, PAINT.1]);
    data.extend([MOVED.0, MOVED.1, DESKTOP.0, DESKTOP.1, SCRIPT.0, SCRIPT.1]);
    data.extend([
        AXUM_PER_CPU.1,
        AXUM_PER_CPU.2,
        AXUM_PER_MIB.1,
        AXUM_PER_MIB.2,
        DROGON_PER_MIB.1,
        DROGON_PER_MIB.2,
        PHOENIX_MOVED.1,
        PHOENIX_MOVED.2,
        ASTRO_SCRIPT.1,
        ASTRO_SCRIPT.2,
        LEPTOS_SCRIPT.1,
        LEPTOS_SCRIPT.2,
    ]);
    data.extend(MEASURED_AT.iter().flat_map(|&(commit, version, round)| [commit, version, round]));
    data.extend(APPS);
    data
}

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
                <h3 class={Heading}>"The workload groups, each against other frameworks"</h3>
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
                                let run = group.run;
                                <tr>
                                    <th scope="row">
                                        <a href={links::report(group.workload)}>{group.name}</a>
                                        <span class={Measured}>{run.measures}</span>
                                        <span class={Ran}>{run.date} ", " {run.host}</span>
                                    </th>
                                    <td>{group.corten}</td>
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
                <p class={Conditions}>
                    "Conditions. Every figure is measured, none estimated, on one DigitalOcean droplet of the size given for each group. Each result is for the commit shown for its run, not necessarily the current release. Each report gives its host, its passes and what its figures do and do not show, and the "
                    <a href={links::results()}>"results index"</a>
                    " lists every group's run. The method is in "
                    <a href={links::performance()}>"docs/performance.md"</a>
                    "."
                </p>
            </section>
            <section class={(Part, Trails)}>
                <h3 class={Heading}>"Where Corten trails"</h3>
                <p class={Lede}>
                    for (_, said, _) in TRAILING {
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

    /// The groups' published results, which only the tests read: the site's image is built
    /// without `bench/` (the repository's `.dockerignore`), so the page carries what it shows.
    impl Workload {
        /// Its directory under `bench/results/`, as the results index names it.
        pub fn dir(self) -> &'static str {
            match self {
                Workload::CatalogPage => "catalog-page",
                Workload::LocalizedMarketplace => "localized-marketplace",
                Workload::Hardening => "hardening",
                Workload::JsonApi => "json-api",
                Workload::MixedProduction => "mixed-production",
                Workload::FullstackBrowser => "fullstack-browser",
                Workload::ClientHeavy => "client-heavy",
                Workload::LiveDelivery => "live-delivery",
                Workload::RecoverableLive => "recoverable-live",
            }
        }

        /// Its published report.
        pub fn report(self) -> &'static str {
            match self {
                Workload::CatalogPage => include_str!("../../../bench/results/catalog-page/report.md"),
                Workload::LocalizedMarketplace => include_str!("../../../bench/results/localized-marketplace/report.md"),
                Workload::Hardening => include_str!("../../../bench/results/hardening/report.md"),
                Workload::JsonApi => include_str!("../../../bench/results/json-api/report.md"),
                Workload::MixedProduction => include_str!("../../../bench/results/mixed-production/report.md"),
                Workload::FullstackBrowser => include_str!("../../../bench/results/fullstack-browser/report.md"),
                Workload::ClientHeavy => include_str!("../../../bench/results/client-heavy/report.md"),
                Workload::LiveDelivery => include_str!("../../../bench/results/live-delivery/report.md"),
                Workload::RecoverableLive => include_str!("../../../bench/results/recoverable-live/report.md"),
            }
        }
    }

    /// The rows of the results index: the group's directory, what it measures, the measured
    /// commit and the day, in its order.
    fn index() -> Vec<Vec<String>> {
        RESULTS
            .lines()
            .skip_while(|line| !line.starts_with("<!-- Group index -->"))
            .take_while(|line| !line.starts_with("<!-- End group index -->"))
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Group |"))
            .map(cells)
            .collect()
    }

    /// The certificate lists every group of the results index, in its order, with the run the
    /// index gives it, and each group's report says the same commit and day and the host.
    #[test]
    fn the_groups_are_the_results_index() {
        let dirs: Vec<&str> = GROUPS.iter().map(|group| group.workload.dir()).collect();
        let index = index();
        assert_eq!(
            index.iter().map(|row| row[0].as_str()).collect::<Vec<_>>(),
            dirs,
            "a group was added to or left out of the results index, or moved in it"
        );
        for (group, row) in GROUPS.iter().zip(&index) {
            let run = group.run;
            assert_eq!(
                (row[1].as_str(), row[2].as_str(), row[3].as_str()),
                (run.measures, format!("`{}`", run.commit).as_str(), run.date),
                "{}: republished? Give it the index's run in GROUPS",
                group.name
            );
            let report = group.workload.report();
            assert!(report.contains(&format!("Measured commit: `{}", run.commit)), "{}: commit", group.name);
            assert!(report.contains(&format!("Host: `{}`", run.host)), "{}: host", group.name);
            assert!(report.contains(&format!("Started (UTC): {}T", run.date)), "{}: date", group.name);
            let link = links::report(group.workload).to_string();
            assert!(link.ends_with(&format!("/bench/results/{}/report.md", group.workload.dir())), "{link}");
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
            .map(|group| (group.workload, group.corten))
            .chain(TRAILING.iter().map(|&(workload, said, _)| (workload, said)));
        for (workload, text) in said {
            for number in numbers(text) {
                assert!(reported(workload.report(), &number), "{}'s report has no {number}: {text}", workload.dir());
            }
        }
        assert_eq!(numbers("p95 27.5 ms, 41,451 a second, 12/12 cells, catalog-v1."), ["95", "27.5", "41,451", "12", "12", "1"]);
        assert!(reported("| 41,451 [39,693, 42,933] | 3996.6855 |", "3,997") && !reported("| 41,451 |", "41,452"));
    }

    /// A text with each run of white space made one space.
    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The rows of a report's tables whose first cell is `app`.
    fn rows_of<'a>(report: &'a str, app: &'a str) -> impl Iterator<Item = Vec<String>> + 'a {
        report.lines().filter(|line| line.starts_with('|')).map(cells).filter(move |row| row[0] == app)
    }

    /// A cell's first number: `3996.68 [3944.53, 4050.54]` is 3996.68, and a cell with none, as
    /// `passed (2/2)` or `240/240`, is not a number.
    fn first(cell: &str) -> f64 {
        cell.split_whitespace().next().and_then(|n| n.replace(',', "").parse().ok()).unwrap_or(f64::NAN)
    }

    /// A report's tables: the `###` heading each is under (empty where it is under none), its
    /// column heads and its rows.
    fn tables(report: &str) -> Vec<(String, Vec<String>, Vec<Vec<String>>)> {
        let lines: Vec<&str> = report.lines().collect();
        let (mut found, mut heading, mut at) = (Vec::new(), String::new(), 0);
        while at < lines.len() {
            if let Some(title) = lines[at].strip_prefix("### ") {
                heading = title.to_string();
            } else if lines[at].starts_with('|') && lines.get(at + 1).is_some_and(|next| next.starts_with("|---")) {
                let heads = cells(lines[at]);
                at += 2;
                let mut rows = Vec::new();
                while at < lines.len() && lines[at].starts_with('|') {
                    rows.push(cells(lines[at]));
                    at += 1;
                }
                found.push((heading.clone(), heads, rows));
                continue;
            }
            at += 1;
        }
        found
    }

    /// Every column of a report's tables with a row an app in which another app did better than
    /// Corten: the table's heading, the column, and those apps in the table's order. More is better
    /// in a rate; less in a time, a memory or a CPU cost. A closed loop's CPU % is how busy the app
    /// was, not a cost, and a failed profile is no result, so neither is compared.
    fn behind_corten(report: &str) -> Vec<(String, String, Vec<String>)> {
        let mut behind = Vec::new();
        for (heading, heads, rows) in tables(report) {
            if !["Adapter", "Framework"].contains(&heads[0].as_str()) {
                continue;
            }
            let Some(ours) = rows.iter().find(|row| row[0] == "corten") else { continue };
            for (column, head) in heads.iter().enumerate().skip(1) {
                let more = head.contains("req/s") || head.contains("Requests/CPU-second");
                let mine = first(&ours[column]);
                if head == "CPU %" || mine.is_nan() {
                    continue;
                }
                let better: Vec<String> = rows
                    .iter()
                    .filter(|row| row[0] != "corten" && !row[0].starts_with("Fail:"))
                    .filter(|row| {
                        let theirs = first(&row[column]);
                        if more { theirs > mine } else { theirs < mine }
                    })
                    .map(|row| row[0].clone())
                    .collect();
                if !better.is_empty() {
                    behind.push((heading.clone(), head.clone(), better));
                }
            }
        }
        behind
    }

    /// An app of a report as the certificate names it.
    fn named(app: &str) -> &'static str {
        match app {
            "aspnet" => "ASP.NET",
            "axum-maud" => "axum + Maud",
            "django" => "Django",
            "drogon" => "Drogon",
            "express" => "Express",
            "gin" => "Gin",
            "leptos" => "Leptos",
            "ntex" => "ntex",
            "nextjs" => "Next.js",
            "phoenix" => "Phoenix",
            "rails" => "Rails",
            "laravel" => "Laravel",
            "react" => "React",
            "solid" => "Solid",
            "topcoat" => "Topcoat",
            _ => panic!("say how the certificate names {app}"),
        }
    }

    /// Each column where Corten trails names every app ahead. A new gap fails here until
    /// the certificate describes it, and a gap that closes must come out.
    #[test]
    fn every_column_where_corten_trails_is_named() {
        for (workload, said, behind) in TRAILING {
            let found = match workload {
                Workload::JsonApi => behind_in_json_api(),
                _ => behind_corten(workload.report()),
            };
            let declared: Vec<(String, String, Vec<String>)> = behind
                .iter()
                .map(|(heading, column, _, apps)| {
                    (heading.to_string(), column.to_string(), apps.iter().map(|app| app.to_string()).collect())
                })
                .collect();
            assert_eq!(found, declared, "{}", workload.dir());
            // Each column is said in its own words, and each app ahead in it is named.
            for (_, column, words, apps) in behind {
                assert!(said.contains(words), "{}: {column}: the sentence no longer says {words:?}", workload.dir());
                for app in *apps {
                    assert!(said.contains(named(app)), "{}: {column}: {app} is not named", workload.dir());
                }
            }
        }
        for group in [
            Workload::LiveDelivery,
            Workload::RecoverableLive,
            Workload::JsonApi,
            Workload::LocalizedMarketplace,
            Workload::ClientHeavy,
        ] {
            assert!(TRAILING.iter().any(|trailing| trailing.0 == group), "{}", group.dir());
        }
        // The parsing, on a table of each kind.
        let table = "### A / 64-user closed loop\n\n| Framework | req/s | p95 ms | CPU % |\n|---|---|---|---|\n| corten | 10 [9-11] | 2.0 | 99 |\n| gin | 12 | 1.5 [1-2] | 80 |\n| Fail: rails | 90 | 0.1 | 1 |\n| leptos | 8 | 3.0 | 70 |";
        let found = behind_corten(table);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].1.as_str(), found[0].2.as_slice()), ("req/s", ["gin".to_string()].as_slice()));
        assert_eq!((found[1].0.as_str(), found[1].1.as_str()), ("A / 64-user closed loop", "p95 ms"));
    }

    /// A table's apps by one column, best first, and its rows: the table under `heading` with
    /// that column.
    fn ranked(report: &str, heading: &str, column: &str, more: bool) -> Vec<(String, f64)> {
        let (_, heads, rows) = tables(report)
            .into_iter()
            .find(|(under, heads, _)| under == heading && heads.iter().any(|head| head == column))
            .unwrap_or_else(|| panic!("no table {heading} with {column}"));
        let at = heads.iter().position(|head| head == column).expect("the column");
        let mut ranked: Vec<(String, f64)> =
            rows.iter().map(|row| (row[0].clone(), first(&row[at]))).filter(|(_, value)| !value.is_nan()).collect();
        ranked.sort_by(|a, b| if more { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) });
        ranked
    }

    /// The first two of a ranking, as the certificate writes them: Corten's and the next app's,
    /// each rounded to `decimals`.
    fn top_two(ranked: &[(String, f64)], decimals: usize) -> (String, String, String) {
        let write = |value: f64| {
            if decimals == 0 { grouped(value.round() as u32) } else { format!("{value:.decimals$}") }
        };
        assert_eq!(ranked[0].0, "corten", "Corten is not first: {ranked:?}");
        (ranked[1].0.clone(), write(ranked[0].1), write(ranked[1].1))
    }

    /// The fractions written in `text`: `12/12`, `228/240`.
    fn fractions(text: &str) -> Vec<&str> {
        text.split(|c: char| !c.is_ascii_digit() && c != '/')
            .filter(|word| word.split('/').count() == 2 && word.split('/').all(|n| !n.is_empty()))
            .collect()
    }

    /// What the certificate says in Corten's favour is worked out from the reports: who is first
    /// and second, by how much, and the counts in Corten's own row.
    #[test]
    fn what_is_said_for_corten_is_the_reports() {
        let said = |workload: Workload| GROUPS.iter().find(|group| group.workload == workload).expect("the group").corten;
        // Catalog Page: first from memory and over HTTP, axum + Maud second in both.
        let catalog = Workload::CatalogPage.report();
        let mut against = Vec::new();
        for column in ["Memory page successful req/s", "HTTP page successful req/s"] {
            let (next, ours, theirs) = top_two(&ranked(catalog, "", column, true), 0);
            assert_eq!(next, "axum-maud", "{column}");
            against.push((ours, theirs));
        }
        let catalog_said = format!(
            "{} successful requests a second from memory and {} over HTTP, ahead of axum + Maud's {} and {}",
            against[0].0, against[1].0, against[0].1, against[1].1
        );
        assert!(said(Workload::CatalogPage).contains(&catalog_said), "{catalog_said}");
        let (_, _, apps) = tables(catalog).into_iter().find(|(_, heads, _)| heads[0] == "Framework").expect("Catalog apps");
        assert_eq!(apps.len(), 8);
        assert_eq!(apps.iter().find(|row| row[0] == "fastapi").expect("FastAPI's row")[3], "Fail");
        assert!(apps.iter().filter(|row| row[0] != "fastapi").all(|row| row[3] == "Pass"));
        let far_side = "Corten served more pages a second than axum with Maud at 64 users, from memory and over HTTP";
        assert!(flat(include_str!("after.rs")).contains(far_side), "after.rs does not say {far_side}");

        // Localized Marketplace: first at 64 users, Topcoat next for HTML and ASP.NET for JSON.
        let localized = Workload::LocalizedMarketplace.report();
        let cases = [
            ("HTML from memory", "Rotating pages (en-US/fr-FR/de-DE) / Memory source", "topcoat"),
            ("HTML over HTTP", "Rotating pages (en-US/fr-FR/de-DE) / HTTP source", "topcoat"),
            ("JSON from memory", "Locale-neutral JSON / Memory source", "aspnet"),
            ("JSON over HTTP", "Locale-neutral JSON / HTTP source", "aspnet"),
        ];
        for (case, source, other) in cases {
            let heading = format!("{source} · Browser offer / 64-user closed loop");
            let (next, ours, theirs) = top_two(&ranked(localized, &heading, "req/s", true), 0);
            assert_eq!(next, other, "{case}");
            let written = format!("{case} {ours} against {}'s {theirs}", named(other));
            assert!(said(Workload::LocalizedMarketplace).contains(&written), "{written}");
        }
        for profile in ["Fixed 150 req/s", "256-user closed loop"] {
            assert!(
                tables(localized).iter().any(|(heading, _, rows)| {
                    heading.ends_with(profile) && rows.iter().any(|row| row[0].starts_with("Fail: "))
                })
            );
        }
        // Where it trails, by at most the largest cold-start gap between Corten and the soonest app.
        let mut widest = 0.0_f64;
        for (heading, heads, rows) in tables(localized) {
            if !heading.ends_with("Cold start") {
                continue;
            }
            let ours = rows.iter().find(|row| row[0] == "corten").expect("Corten's row");
            for column in 1..heads.len() {
                let soonest = rows.iter().map(|row| first(&row[column])).fold(f64::INFINITY, f64::min);
                widest = widest.max(first(&ours[column]) - soonest);
            }
        }
        let trails = TRAILING.iter().find(|trailing| trailing.0 == Workload::LocalizedMarketplace).expect("the group").1;
        assert!(trails.contains(&format!("by up to {} ms", widest.round())), "widest cold-start gap {widest}");

        // JSON API: first in both payloads from memory and over the upstream, and who is next.
        let json = Workload::JsonApi.report();
        let cases = [
            ("catalog-v1", "fixture", "ntex"),
            ("marketplace-v2", "fixture", "ntex"),
            ("catalog-v1", "api", "axum-maud"),
            ("marketplace-v2", "api", "axum-maud"),
        ];
        for (payload, source, other) in cases {
            let mut rates: Vec<(String, f64)> = json
                .lines()
                .filter(|line| line.starts_with("| "))
                .map(cells)
                .filter(|row| row.len() > 4 && row[1] == format!("{payload} / {source}") && !row[4].contains("unverified"))
                .map(|row| (row[0].clone(), first(&row[4])))
                .collect();
            rates.sort_by(|a, b| b.1.total_cmp(&a.1));
            let (next, ours, theirs) = top_two(&rates, 0);
            assert_eq!(next, other, "{payload} / {source}");
            // The first payload from memory says its unit; the rest leave it understood.
            let unit = if (payload, source) == ("catalog-v1", "fixture") { " requests a second" } else { "" };
            let written = format!("{payload} {ours}{unit} against {}'s {theirs}", named(other));
            assert!(said(Workload::JsonApi).contains(&written), "{written}");
        }
        let (_, _, outcomes) = tables(json).into_iter().find(|(_, heads, _)| heads[1] == "Case").expect("JSON API outcomes");
        assert_eq!(outcomes.len(), 120);
        let failed: Vec<_> = outcomes.iter().filter(|row| row[3] != "none" || row[4] != "none" || row[6] != "0/0/0").collect();
        assert_eq!(failed.len(), 2);
        assert!(failed.iter().all(|row| row[0] == "fastapi" && row[2] == "sat256" && row[4] == "none"));

        // Client Heavy: Corten was fastest to mount, while Solid created rows slightly faster.
        let (next, ours, theirs) = top_two(&ranked(Workload::ClientHeavy.report(), "", "Mount-ready (ms)", false), 1);
        assert_eq!(next, "react");
        assert!(said(Workload::ClientHeavy).contains(&format!("({ours} ms against {}'s {theirs} ms)", named(&next))));
        let rows = ranked(Workload::ClientHeavy.report(), "", "Create 1000 rows (ms)", false);
        assert_eq!((rows[0].0.as_str(), rows[1].0.as_str()), ("solid", "corten"));
        assert!(
            said(Workload::ClientHeavy)
                .contains(&format!("Solid created 1000 rows in {:.1} ms against Corten's {:.1} ms", rows[0].1, rows[1].1))
        );

        // Live Delivery: Gin had the smallest memory sample and Corten the next smallest.
        let memory = ranked(Workload::LiveDelivery.report(), "", "Current MiB", false);
        assert_eq!((memory[0].0.as_str(), memory[1].0.as_str()), ("gin", "corten"));
        let written = format!("({:.1} MiB against Gin's {:.1} MiB)", memory[1].1, memory[0].1);
        assert!(said(Workload::LiveDelivery).contains(&written), "{written}");

        // Recoverable Live: every journey passed, and the smallest memory sample, Leptos's next.
        let recoverable = Workload::RecoverableLive.report();
        assert_eq!(rows_of(recoverable, "corten").next().expect("Corten's row")[1], "passed (6/6)");
        assert!(recoverable.contains("pass/fail within their 10-second bound"));
        let (next, ours, theirs) = top_two(&ranked(recoverable, "", "Current MiB", false), 1);
        assert_eq!(next, "leptos");
        assert!(said(Workload::RecoverableLive).contains(&format!("({ours} MiB against Leptos's {theirs} MiB)")));

        // Hardening: qualified, the matrix whole, and Spring the one with gaps.
        let hardening = Workload::Hardening.report();
        let corten = rows_of(hardening, "corten").next().expect("Corten's row");
        assert_eq!((corten[1].as_str(), corten[2].as_str()), ("12/12", "qualified"));
        let gaps: Vec<String> = hardening
            .lines()
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Adapter"))
            .map(cells)
            .filter(|row| row[2] != "qualified")
            .map(|row| row[0].clone())
            .collect();
        assert_eq!(gaps, ["spring"]);
        assert!(hardening.contains("108/108 cells observed."));

        // Mixed Production: every adapter passed every check, and the gate.
        let mixed = Workload::MixedProduction.report();
        let checks: Vec<String> = mixed
            .lines()
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Adapter"))
            .map(|line| cells(line)[1].clone())
            .collect();
        assert_eq!((checks.len(), checks.iter().all(|check| check == "Pass: 53/53")), (9, true), "{checks:?}");
        assert!(said(Workload::MixedProduction).contains("all nine adapters passed"));
        assert!(mixed.contains("The run passed the functional gate."));

        // Fullstack Browser: Corten's every case, and Leptos the one that failed any.
        let fullstack = Workload::FullstackBrowser.report();
        let failed: Vec<(String, String)> = fullstack
            .lines()
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Adapter"))
            .map(cells)
            .filter(|row| row[4] != "0")
            .map(|row| (row[0].clone(), row[4].clone()))
            .collect();
        assert_eq!(failed, [("leptos".to_string(), "12".to_string())]);
        assert!(fullstack.contains("228/240 captured") && fullstack.contains("The run did not qualify."));

        // Every count the certificate gives is the report's, and its first is in Corten's own row.
        for group in &GROUPS {
            let report = group.workload.report();
            let counts = fractions(group.corten);
            for count in &counts {
                assert!(report.contains(count), "{}: {count}", group.name);
            }
            if let Some(count) = counts.first() {
                let mine = rows_of(report, "corten").any(|row| row.iter().any(|cell| cell.contains(count)));
                assert!(mine, "{}: {count} is not in Corten's row", group.name);
            }
        }
        assert_eq!(fractions("Qualified, 12/12 cells; 228/240 on 2026-12-13."), ["12/12", "228/240"]);
    }

    /// The JSON API table has one row per app and case. Compare only verified rows of the same case.
    fn behind_in_json_api() -> Vec<(String, String, Vec<String>)> {
        let (_, heads, rows) = tables(Workload::JsonApi.report())
            .into_iter()
            .find(|(_, heads, _)| heads[1] == "Payload / source")
            .expect("JSON API headline table");
        assert_eq!(heads[4..8], ["req/s", "req/CPU-s", "Peak MiB", "p95 ms"]);
        let mut behind = Vec::new();
        for case in ["catalog-v1 / fixture", "catalog-v1 / api", "marketplace-v2 / fixture", "marketplace-v2 / api"] {
            let rows: Vec<_> = rows.iter().filter(|row| row[1] == case && !row[4].contains("unverified")).collect();
            let ours = rows.iter().find(|row| row[0] == "corten").expect("Corten's row");
            for (column, more) in [(4, true), (5, true), (6, false), (7, false)] {
                let mine = first(&ours[column]);
                let better: Vec<String> = rows
                    .iter()
                    .filter(|row| if more { first(&row[column]) > mine } else { first(&row[column]) < mine })
                    .map(|row| row[0].clone())
                    .collect();
                if !better.is_empty() {
                    behind.push((case.to_string(), heads[column].clone(), better));
                }
            }
        }
        behind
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
