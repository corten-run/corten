//! The measurements, laid out as a mill test certificate. The latest run of each workload group
//! comes first, with each current result held to its published report in `bench/results/`.
use std::sync::LazyLock;

use corten::prelude::*;

use crate::{layout::Static, links};

#[derive(Id)]
pub struct CertificateId;

const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

pub static RELEASE: LazyLock<Option<(&'static str, &'static str)>> = LazyLock::new(|| {
    CHANGELOG.lines().find_map(|line| {
        let (version, date) = line.strip_prefix("## ")?.split_once(" (")?;
        let date = date.strip_suffix(')')?;
        let numbered = version.split('.').count() == 3
            && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        numbered.then_some((version, date))
    })
});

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

#[derive(Clone, Copy)]
pub struct Run {
    pub measures: &'static str,
    pub commit: &'static str,
    pub date: &'static str,
    pub host: &'static str,
}

pub struct Group {
    pub workload: Workload,
    pub name: &'static str,
    pub run: Run,
    pub corten: &'static str,
}

const SHARED_RUN: Run = Run { measures: "", commit: "2c95a9b3685a", date: "2026-12-20", host: "c-8" };
/// The nightly run the speed groups' latest results come from.
const NIGHTLY_RUN: Run = Run { measures: "", commit: "bc3997308abc", date: "2026-12-22", host: "c-8" };
/// The first run of the two live groups over five passes.
const LIVE_RUN: Run = Run { measures: "", commit: "8d0802448f58", date: "2026-12-22", host: "c-8" };
/// Fullstack Browser is the weekly group and remains on its last run.
const FULLSTACK_RUN: Run = Run { measures: "", commit: "12de6b2574ff", date: "2026-12-13", host: "c-8" };

/// JSON API uses the current nightly run on its c-32 host.
const JSON_API_RUN: Run = Run { measures: "", commit: "bc3997308abc", date: "2026-12-22", host: "c-32" };

pub const GROUPS: [Group; 9] = [
    Group {
        workload: Workload::CatalogPage,
        name: "Catalog Page",
        run: Run { measures: "Lean HTML rendering from memory and an HTTP upstream", host: "c-32", ..NIGHTLY_RUN },
        corten: "At 64 users, 41,530 successful requests a second from memory and 12,313 over HTTP, ahead of axum + Maud's 35,993 and 11,214. FastAPI timed out at 256 users, so the report is incomplete.",
    },
    Group {
        workload: Workload::LocalizedMarketplace,
        name: "Localized Marketplace",
        run: Run { measures: "Localized HTML and neutral JSON under production load", ..NIGHTLY_RUN },
        corten: "At 64 users with a browser's Accept-Encoding, the highest median requests a second in all four cases: HTML from memory 9,252 against Topcoat's 2,022, HTML over HTTP 3,948 against Topcoat's 1,550, JSON from memory 19,550 against ASP.NET's 5,782, JSON over HTTP 6,391 against ASP.NET's 2,715. The report marks other adapters' failed 256-user profiles.",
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
        run: Run { measures: "JSON API throughput, request latency, and server cost", ..JSON_API_RUN },
        corten: "At 64 users, the highest requests a second in all four cases: from memory, catalog-v1 56,938 requests a second against ntex's 49,923 and marketplace-v2 47,610 against ntex's 34,705; over an HTTP upstream, catalog-v1 19,478 against ntex's 17,642 and marketplace-v2 13,623 against axum + Maud's 10,397. FastAPI recorded two failed requests across the loads.",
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
        run: Run { measures: "Native Marketplace journeys across browser profiles", ..FULLSTACK_RUN },
        corten: "24/24 cases. The group captured 228/240 and did not qualify because Leptos's 12 JavaScript cases failed.",
    },
    Group {
        workload: Workload::ClientHeavy,
        name: "Client Heavy",
        run: Run { measures: "Mounting and updating interactive browser screens", ..NIGHTLY_RUN },
        corten: "Corten had the lowest mount-ready time at 42.5 ms against React's 46.6 ms and created 1000 rows in 66.0 ms against Solid's 70.7 ms. Three samples per adapter, not a ranking.",
    },
    Group {
        workload: Workload::LiveDelivery,
        name: "Live Delivery",
        run: Run { measures: "Delivery and slow-reader behavior with bounded browser fan-out", ..LIVE_RUN },
        corten: "At four clients, 196 µs of server CPU for each update delivered against Gin's 265, with Leptos's 204 within the spread. The median update reached the page in 2.4 ms, level with Gin's 2.3 and behind Drogon's 1.6. Medians of five passes.",
    },
    Group {
        workload: Workload::RecoverableLive,
        name: "Recoverable Live",
        run: Run { measures: "Reconnect, replay, and snapshot recovery plus bounded fan-out", ..LIVE_RUN },
        corten: "6/6 journeys passed, with each required recovery within 10 seconds. At four clients, 194 µs of server CPU for each update delivered and a median arrival of 2.3 ms, both level with Leptos's 194 and 2.3; no app was ahead beyond the spread. Medians of five passes; Laravel completed the four-client level in three of them.",
    },
];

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

pub type Behind = &'static [(&'static str, &'static str, &'static str, &'static [&'static str])];

pub const TRAILING: [(Workload, &str, Behind); 2] = [
    (
        Workload::LiveDelivery,
        "In Live Delivery, Drogon's updates arrived sooner at one, two and four clients (a median of 1.5, 1.5 and 1.6 ms against Corten's 2.3, 2.3 and 2.4), and Drogon had a lower p95 at four (2.3 ms against 3.0). Gin used less memory at four clients (7.2 MiB against Corten's 9.2).",
        &[
            ("", "Arrival p50 ms (1 client)", "Drogon's updates arrived sooner at one, two and four clients", &["drogon"]),
            ("", "Arrival p50 ms (2 clients)", "Drogon's updates arrived sooner at one, two and four clients", &["drogon"]),
            ("", "Arrival p50 ms (4 clients)", "Drogon's updates arrived sooner at one, two and four clients", &["drogon"]),
            ("", "Arrival p95 ms (4 clients)", "Drogon had a lower p95 at four", &["drogon"]),
            ("", "Current MiB (4 clients)", "Gin used less memory", &["gin"]),
        ],
    ),
    (
        Workload::LocalizedMarketplace,
        "In Localized Marketplace, Corten trailed by up to 90 ms from container start to the first 200 with identity encoding. Topcoat had a lower first-200 time for rotating HTML from memory (209 ms against 216), Gin had a lower successful request time for rotating HTML from memory (12.03 ms against 12.06), Topcoat and Leptos served rotating HTML over HTTP sooner (186 and 184 ms against 195), Topcoat, Leptos and Gin had lower successful request times for rotating HTML over HTTP (16.67, 16.69 and 17.89 ms against 18.53), Topcoat served locale-neutral JSON from memory sooner (208 ms against 212), Leptos and Gin had lower successful request times for locale-neutral JSON from memory (12.46 and 11.84 ms against 13.09), Topcoat, Leptos, Gin and Drogon served locale-neutral JSON over HTTP sooner (187, 192, 202 and 220 ms against 277), and Topcoat, Leptos, Gin and Drogon had lower successful request times for locale-neutral JSON over HTTP (16.08, 15.80, 17.66 and 17.44 ms against 20.35).",
        &[
            (
                "Rotating pages (en-US/fr-FR/de-DE) / Memory source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Topcoat had a lower first-200 time for rotating HTML from memory",
                &["topcoat"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / Memory source · Identity offer / Cold start",
                "Successful request ms",
                "Gin had a lower successful request time for rotating HTML from memory",
                &["gin"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / HTTP source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Topcoat and Leptos served rotating HTML over HTTP sooner",
                &["topcoat", "leptos"],
            ),
            (
                "Rotating pages (en-US/fr-FR/de-DE) / HTTP source · Identity offer / Cold start",
                "Successful request ms",
                "Topcoat, Leptos and Gin had lower successful request times for rotating HTML over HTTP",
                &["topcoat", "leptos", "gin"],
            ),
            (
                "Locale-neutral JSON / Memory source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Topcoat served locale-neutral JSON from memory sooner",
                &["topcoat"],
            ),
            (
                "Locale-neutral JSON / Memory source · Identity offer / Cold start",
                "Successful request ms",
                "Leptos and Gin had lower successful request times for locale-neutral JSON from memory",
                &["leptos", "gin"],
            ),
            (
                "Locale-neutral JSON / HTTP source · Identity offer / Cold start",
                "First 200 from container start ms",
                "Topcoat, Leptos, Gin and Drogon served locale-neutral JSON over HTTP sooner",
                &["topcoat", "leptos", "gin", "drogon"],
            ),
            (
                "Locale-neutral JSON / HTTP source · Identity offer / Cold start",
                "Successful request ms",
                "Topcoat, Leptos, Gin and Drogon had lower successful request times for locale-neutral JSON over HTTP",
                &["topcoat", "leptos", "gin", "drogon"],
            ),
        ],
    ),
];

#[allow(dead_code)]
pub(crate) fn number_data() -> Vec<&'static str> {
    let mut data = Vec::new();
    for group in &GROUPS {
        data.extend([group.name, group.run.measures, group.run.commit, group.run.date, group.run.host, group.corten]);
    }
    for (_, said, columns) in &TRAILING {
        data.push(*said);
        for (case, column, words, apps) in columns.iter().copied() {
            data.extend([case, column, words]);
            data.extend(apps.iter().copied());
        }
    }
    data
}

#[component(css)]
pub fn Certificate<'a>(req: &'a Req) -> impl Render {
    html! {
        <article id={CertificateId} class={Certificate}>
            <header class={Head}>
                <img src={req.asset(Static::LOCKUP_SVG)} alt="Corten" width="170" height="40" class={Mark}>
                <div>
                    <h2 class={Title}>"Mill test certificate"</h2>
                    <p class={Standard}>
                        "The latest run of each workload group, with its conditions and report. Historical tables remain in "
                        <a href={links::performance()}>"docs/performance.md"</a> "."
                    </p>
                </div>
                <dl class={Heat}>
                    <div>
                        <dt>"Current release"</dt>
                        <dd>
                            match *RELEASE {
                                Some((version, date)) => { "corten-run " {version} ", " {date} }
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
                                    if groups == 1 { " group)" } else { " groups)" }
                                </span>
                            }
                        </dd>
                    </div>
                    <div>
                        <dt>"This sheet"</dt>
                        <dd>
                            "built from " {crate::HEAT}
                            if crate::DIRTY { ", with changes not yet committed" }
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
                    "Each group runs the same workload on one host. Its report is an observation at the shown commit and host, not a ranking between runs; a failed or incomplete result is not a zero."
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
                    "Figures are measured on the stated DigitalOcean host and commit. The "
                    <a href={links::results()}>"results index"</a> " and " <a href={links::performance()}>"method"</a>
                    " give the full record."
                </p>
            </section>
            <section class={(Part, Trails)}>
                <h3 class={Heading}>"Where Corten trails"</h3>
                <p class={Lede}>
                    for (_, said, _) in TRAILING {
                        {said} " "
                    }
                    <a href={links::results()}>"Read every report."</a>
                </p>
            </section>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RESULTS: &str = include_str!("../../../bench/results/README.md");

    impl Workload {
        fn dir(self) -> &'static str {
            match self {
                Self::CatalogPage => "catalog-page",
                Self::LocalizedMarketplace => "localized-marketplace",
                Self::Hardening => "hardening",
                Self::JsonApi => "json-api",
                Self::MixedProduction => "mixed-production",
                Self::FullstackBrowser => "fullstack-browser",
                Self::ClientHeavy => "client-heavy",
                Self::LiveDelivery => "live-delivery",
                Self::RecoverableLive => "recoverable-live",
            }
        }
        fn report(self) -> &'static str {
            match self {
                Self::CatalogPage => include_str!("../../../bench/results/catalog-page/report.md"),
                Self::LocalizedMarketplace => include_str!("../../../bench/results/localized-marketplace/report.md"),
                Self::Hardening => include_str!("../../../bench/results/hardening/report.md"),
                Self::JsonApi => include_str!("../../../bench/results/json-api/report.md"),
                Self::MixedProduction => include_str!("../../../bench/results/mixed-production/report.md"),
                Self::FullstackBrowser => include_str!("../../../bench/results/fullstack-browser/report.md"),
                Self::ClientHeavy => include_str!("../../../bench/results/client-heavy/report.md"),
                Self::LiveDelivery => include_str!("../../../bench/results/live-delivery/report.md"),
                Self::RecoverableLive => include_str!("../../../bench/results/recoverable-live/report.md"),
            }
        }
    }

    fn cells(line: &str) -> Vec<String> {
        line.trim_matches('|').split('|').map(|cell| cell.trim().replace("**", "")).collect()
    }
    fn index() -> Vec<Vec<String>> {
        RESULTS
            .lines()
            .skip_while(|line| !line.starts_with("<!-- Group index -->"))
            .take_while(|line| !line.starts_with("<!-- End group index -->"))
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Group |"))
            .map(cells)
            .collect()
    }

    #[test]
    fn the_release_is_the_changelogs_newest() {
        let (version, date) = RELEASE.expect("CHANGELOG.md records a release");
        assert!(CHANGELOG.contains(&format!("## {version} ({date})")));
    }

    #[test]
    fn the_groups_are_the_results_index() {
        let index = index();
        assert_eq!(
            index.iter().map(|row| row[0].as_str()).collect::<Vec<_>>(),
            GROUPS.iter().map(|g| g.workload.dir()).collect::<Vec<_>>()
        );
        for (group, row) in GROUPS.iter().zip(index) {
            let run = group.run;
            assert_eq!(row[1], run.measures, "{}: measured work changed", group.name);
            if group.workload != Workload::JsonApi {
                assert_eq!(
                    (row[1].as_str(), row[2].as_str(), row[3].as_str()),
                    (run.measures, format!("`{}`", run.commit).as_str(), run.date),
                    "{}: republished? Give it the index's run in GROUPS",
                    group.name
                );
            }
            let report = group.workload.report();
            assert!(report.contains(&format!("Measured commit: `{}", run.commit)));
            assert!(report.contains(&format!("Host: `{}`", run.host)));
            assert!(report.contains(&format!("Started (UTC): {}T", run.date)));
        }
        assert_eq!(runs().iter().map(|run| run.2).sum::<usize>(), GROUPS.len());
    }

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

    /// The lowest and highest a cell gives: `2.2 [2.0–2.5] (4/5)` is 2.0 and 2.5, and a cell with no
    /// range is its one number twice.
    fn ends(cell: &str) -> (f64, f64) {
        let Some((low, high)) = cell.split_once('[').and_then(|(_, rest)| rest.split_once(']')?.0.split_once('–')) else {
            return (first(cell), first(cell));
        };
        (first(low), first(high))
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

    /// Every report column with an app that did better than Corten. In a report that says an app is
    /// ahead only when the ranges do not overlap, an app whose range meets Corten's is not ahead.
    fn behind_corten(report: &str) -> Vec<(String, String, Vec<String>)> {
        let apart = report.contains("only when their ranges do not overlap");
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
                        if apart {
                            let ((low, high), (our_low, our_high)) = (ends(&row[column]), ends(&ours[column]));
                            return if more { low > our_high } else { high < our_low };
                        }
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

    /// Each column where Corten trails names every app ahead.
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
            for (_, column, words, apps) in behind {
                assert!(said.contains(words), "{}: {column}: the sentence no longer says {words:?}", workload.dir());
                for app in *apps {
                    assert!(said.contains(named(app)), "{}: {column}: {app} is not named", workload.dir());
                }
            }
        }
        for group in [Workload::LiveDelivery, Workload::LocalizedMarketplace] {
            assert!(TRAILING.iter().any(|trailing| trailing.0 == group), "{}", group.dir());
        }
        // The certificate says no app was ahead in Recoverable Live, so it has no sentence above.
        assert_eq!(behind_corten(Workload::RecoverableLive.report()), []);
        let table = "### A / 64-user closed loop\n\n| Framework | req/s | p95 ms | CPU % |\n|---|---|---|---|\n| corten | 10 [9-11] | 2.0 | 99 |\n| gin | 12 | 1.5 [1-2] | 80 |\n| Fail: rails | 90 | 0.1 | 1 |\n| leptos | 8 | 3.0 | 70 |";
        let found = behind_corten(table);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].1.as_str(), found[0].2.as_slice()), ("req/s", ["gin".to_string()].as_slice()));
        assert_eq!((found[1].0.as_str(), found[1].1.as_str()), ("A / 64-user closed loop", "p95 ms"));
        let passes = "ahead of another only when their ranges do not overlap\n\n| Adapter | CPU |\n|---|---|\n| corten | 20 [18–22] |\n| gin | 17 [16–18] |\n| leptos | 16 [15–17] (4/5) |\n| rails | failed |";
        assert_eq!(behind_corten(passes), [(String::new(), "CPU".to_string(), vec!["leptos".to_string()])]);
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

    /// The first two of a ranking, as the certificate writes them: Corten's and the next app,
    /// each rounded to `decimals`.
    fn top_two(ranked: &[(String, f64)], decimals: usize) -> (String, String, String) {
        let write = |value: f64| {
            if decimals == 0 { grouped(value.round() as u32) } else { format!("{value:.decimals$}") }
        };
        assert_eq!(ranked[0].0, "corten", "Corten is not first: {ranked:?}");
        (ranked[1].0.clone(), write(ranked[0].1), write(ranked[1].1))
    }

    /// `2401` as the reports write it: `2,401`.
    fn grouped(n: u32) -> String {
        if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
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
        assert_eq!(apps.iter().filter(|row| row[3] == "Pass").count(), 7);
        let far_side = "Corten served more pages a second than axum with Maud at 64 users, from memory and over HTTP";
        assert!(flat(include_str!("after.rs")).contains(far_side), "after.rs does not say {far_side}");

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
        assert!(tables(localized).iter().any(|(heading, _, rows)| {
            heading.ends_with("256-user closed loop") && rows.iter().any(|row| row[0].starts_with("Fail: "))
        }));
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

        let json = Workload::JsonApi.report();
        let cases = [
            ("catalog-v1", "fixture", "ntex"),
            ("marketplace-v2", "fixture", "ntex"),
            ("catalog-v1", "api", "ntex"),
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
            let unit = if (payload, source) == ("catalog-v1", "fixture") { " requests a second" } else { "" };
            let written = format!("{payload} {ours}{unit} against {}'s {theirs}", named(other));
            assert!(said(Workload::JsonApi).contains(&written), "{written}");
        }
        let (_, _, outcomes) = tables(json).into_iter().find(|(_, heads, _)| heads[1] == "Case").expect("JSON API outcomes");
        assert_eq!(outcomes.len(), 120);
        let failed: Vec<_> = outcomes.iter().filter(|row| row[3] != "none" || row[4] != "none" || row[6] != "0/0/0").collect();
        assert_eq!(failed.len(), 1);
        assert!(failed.iter().all(|row| row[0] == "fastapi" && row[2] == "sat256" && row[4] == "none"));
        assert_eq!(failed.iter().map(|row| row[1].clone()).collect::<Vec<_>>(), ["marketplace-v2-api-neutral-json"]);

        // Client Heavy: Corten mounted and created rows fastest.
        let mount = ranked(Workload::ClientHeavy.report(), "", "Mount-ready (ms)", false);
        assert_eq!((mount[0].0.as_str(), mount[1].0.as_str()), ("corten", "react"));
        assert!(said(Workload::ClientHeavy).contains(&format!(
            "Corten had the lowest mount-ready time at {:.1} ms against React's {:.1} ms",
            mount[0].1, mount[1].1
        )));
        let rows = ranked(Workload::ClientHeavy.report(), "", "Create 1000 rows (ms)", false);
        assert_eq!((rows[0].0.as_str(), rows[1].0.as_str()), ("corten", "solid"));
        assert!(
            said(Workload::ClientHeavy)
                .contains(&format!("created 1000 rows in {:.1} ms against Solid's {:.1} ms", rows[0].1, rows[1].1))
        );

        // Live Delivery: Corten used less CPU an update than Gin, and as much as Leptos within the
        // passes' ranges; its updates arrived level with Gin's and after Drogon's.
        let live = |workload: Workload, app: &str, column: &str| {
            let (_, heads, rows) = tables(workload.report()).remove(0);
            let at = heads.iter().position(|head| head == column).expect("the column");
            rows.iter().find(|row| row[0] == app).expect("the app's row")[at].clone()
        };
        let meet = |ours: &str, theirs: &str| ends(ours).0 <= ends(theirs).1 && ends(theirs).0 <= ends(ours).1;
        let [ours, gin, leptos] =
            ["corten", "gin", "leptos"].map(|app| live(Workload::LiveDelivery, app, "CPU µs per update (4 clients)"));
        assert!(ends(&ours).1 < ends(&gin).0 && meet(&ours, &leptos), "{ours}; {gin}; {leptos}");
        let written = format!(
            "{} µs of server CPU for each update delivered against Gin's {}, with Leptos's {} within the spread",
            first(&ours),
            first(&gin),
            first(&leptos)
        );
        assert!(said(Workload::LiveDelivery).contains(&written), "{written}");
        let [ours, gin, drogon] =
            ["corten", "gin", "drogon"].map(|app| live(Workload::LiveDelivery, app, "Arrival p50 ms (4 clients)"));
        assert!(meet(&ours, &gin) && ends(&drogon).1 < ends(&ours).0, "{ours}; {gin}; {drogon}");
        let written = format!(
            "reached the page in {:.1} ms, level with Gin's {:.1} and behind Drogon's {:.1}",
            first(&ours),
            first(&gin),
            first(&drogon)
        );
        assert!(said(Workload::LiveDelivery).contains(&written), "{written}");

        let recoverable = Workload::RecoverableLive.report();
        assert_eq!(rows_of(recoverable, "corten").next().expect("Corten's row")[1], "passed (6/6)");
        assert!(recoverable.contains("pass/fail within their 10-second bound"));
        let [(cpu, their_cpu), (arrival, their_arrival)] =
            ["CPU µs per update (4 clients)", "Arrival p50 ms (4 clients)"].map(|column| {
                let [ours, leptos] = ["corten", "leptos"].map(|app| live(Workload::RecoverableLive, app, column));
                assert!(meet(&ours, &leptos), "{column}: {ours}; {leptos}");
                (first(&ours), first(&leptos))
            });
        let written = format!(
            "{cpu} µs of server CPU for each update delivered and a median arrival of {arrival:.1} ms, both level with Leptos's {their_cpu} and {their_arrival:.1}"
        );
        assert!(said(Workload::RecoverableLive).contains(&written), "{written}");
        assert!(live(Workload::RecoverableLive, "laravel", "CPU µs per update (4 clients)").ends_with("(3/5)"));
        assert!(said(Workload::RecoverableLive).contains("Laravel completed the four-client level in three of them"));
        for workload in [Workload::LiveDelivery, Workload::RecoverableLive] {
            assert!(workload.report().contains("\n5 passes, each with a fresh container"), "{}", workload.dir());
            assert_eq!(live(workload, "corten", "Measured passes"), "5/5", "{}", workload.dir());
            assert!(said(workload).contains("Medians of five passes"), "{}", workload.dir());
        }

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

        let mixed = Workload::MixedProduction.report();
        let checks: Vec<String> = mixed
            .lines()
            .filter(|line| line.starts_with("| ") && !line.starts_with("| Adapter"))
            .map(|line| cells(line)[1].clone())
            .collect();
        assert_eq!((checks.len(), checks.iter().all(|check| check == "Pass: 53/53")), (9, true), "{checks:?}");
        assert!(said(Workload::MixedProduction).contains("all nine adapters passed"));
        assert!(mixed.contains("The run passed the functional gate."));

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
}
