//! The measurements, laid out as a mill test certificate. The latest run of each workload group
//! comes first, with each current result held to its published report in `bench/results/`.
use std::sync::LazyLock;

use corten::prelude::*;

use crate::{layout::Static, links};

#[derive(Id)]
pub struct CertificateId;

const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// The release the site names, and its day: the last one published, which the Site workflow gives
/// its build as `X.Y.Z YYYY-MM-DD`. A build given none names the changelog's newest, whose heading
/// is there from the release's preparation, before it is published.
pub static RELEASE: LazyLock<Option<(&'static str, &'static str)>> =
    LazyLock::new(|| option_env!("CORTEN_SITE_RELEASE").and_then(|given| given.split_once(' ')).or_else(newest));

fn newest() -> Option<(&'static str, &'static str)> {
    CHANGELOG.lines().find_map(|line| {
        let (version, date) = line.strip_prefix("## ")?.split_once(" (")?;
        let date = date.strip_suffix(')')?;
        let numbered = version.split('.').count() == 3
            && version.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        numbered.then_some((version, date))
    })
}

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
const NIGHTLY_RUN: Run = Run { measures: "", commit: "cf73f7e97ea5", date: "2026-12-24", host: "c-8" };
const CLIENT_HEAVY_RUN: Run = Run { measures: "", commit: "ae83e0cf9bac", date: "2026-12-28", host: "c-8" };
const LOCALIZED_MARKETPLACE_RUN: Run = Run { measures: "", commit: "ae83e0cf9bac", date: "2026-12-28", host: "c-8" };
const LIVE_DELIVERY_RUN: Run = Run { measures: "", commit: "ae83e0cf9bac", date: "2026-12-28", host: "c-8" };
/// Recoverable Live is a weekly group and remains on its last run.
const RECOVERABLE_RUN: Run = Run { measures: "", commit: "ba28a7d6c1c4", date: "2026-12-22", host: "c-8" };
/// Fullstack Browser is the weekly group and remains on its last run.
const FULLSTACK_RUN: Run = Run { measures: "", commit: "12de6b2574ff", date: "2026-12-13", host: "c-8" };

/// JSON API uses the current nightly run on its c-32 host.
const JSON_API_RUN: Run = Run { measures: "", commit: "ae83e0cf9bac", date: "2026-12-28", host: "c-32" };

pub const GROUPS: [Group; 9] = [
    Group {
        workload: Workload::CatalogPage,
        name: "Catalog Page",
        run: Run { measures: "Lean HTML rendering from memory and an HTTP upstream", host: "c-32", ..NIGHTLY_RUN },
        corten: "At 64 users, 45,595 successful requests a second from memory and 12,865 over HTTP, ahead of axum + Maud's 36,685 and 12,031. FastAPI failed at 256 users, so the report is incomplete.",
    },
    Group {
        workload: Workload::LocalizedMarketplace,
        name: "Localized Marketplace",
        run: Run { measures: "Localized HTML and neutral JSON under production load", ..LOCALIZED_MARKETPLACE_RUN },
        corten: "At 64 users with a browser's Accept-Encoding, the highest median requests a second in all four cases: HTML from memory 9,531 against Topcoat's 2,139, HTML over HTTP 3,900 against Topcoat's 1,527, JSON from memory 19,804 against ASP.NET's 5,856, JSON over HTTP 6,579 against ASP.NET's 2,739. Failed a load profile: Django.",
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
        corten: "At 64 users, the highest requests a second in all four cases: from memory, catalog-v1 56,305 requests a second against axum + Maud's 50,921 and marketplace-v2 48,728 against ntex's 36,206; over an HTTP upstream, catalog-v1 20,143 against axum + Maud's 17,830 and marketplace-v2 13,935 against axum + Maud's 10,609. Corten had no failed requests; FastAPI recorded three failures in its catalog-v1 HTTP 256-user cell.",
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
        run: Run { measures: "Mounting and updating interactive browser screens", ..CLIENT_HEAVY_RUN },
        corten: "Corten created 1000 rows in 57.1 ms against Solid's 58.0 ms. Svelte had the lowest mount-ready time at 38.8 ms against Corten's 39.9 ms. Three samples per adapter, not a ranking.",
    },
    Group {
        workload: Workload::LiveDelivery,
        name: "Live Delivery",
        run: Run { measures: "Updates to 1,000 and 10,000 clients, and every client reconnecting at once", ..LIVE_DELIVERY_RUN },
        corten: "With 10,000 clients on one core, 99,933 updates delivered a second of the 100,000 sent, with median p99 delay of 180.3 ms (Leptos 246.9; Gin 607.7), and 91 MiB (Drogon 99). When every client dropped at once, all were back in 1,603 ms with nothing missed (Leptos 1,939 ms). These are medians of five passes; overlapping ranges are not rankings.",
    },
    Group {
        workload: Workload::RecoverableLive,
        name: "Recoverable Live",
        run: Run { measures: "Missed updates, expired history and slow readers in a browser, pass or fail", ..RECOVERABLE_RUN },
        corten: "Passed all six journeys, as did the other six apps: normal updates, a disconnect, missed updates, expired history, a gap and a slow reader. Pass or fail, not timings.",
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

/// The cells of the reports where another app did better than Corten, one a line: the group, the
/// case, the column, Corten's median and the apps ahead with theirs, a tab between. The test
/// `where_corten_trails_is_the_reports` writes the file from the reports, which the image is built
/// without.
const TRAILING: &str = include_str!("trailing.tsv");

fn trailing() -> impl Iterator<Item = [&'static str; 5]> {
    TRAILING.lines().filter_map(|line| line.split('\t').collect::<Vec<_>>().try_into().ok())
}

#[allow(dead_code)]
pub(crate) fn number_data() -> Vec<&'static str> {
    let mut data = Vec::new();
    for group in &GROUPS {
        data.extend([group.name, group.run.measures, group.run.commit, group.run.date, group.run.host, group.corten]);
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
                    if TRAILING.is_empty() {
                        "In no case of the latest reports did another app do better than Corten. "
                    } else {
                        "Each case of the latest reports where another app did better than Corten, leaving out an app that failed the case. Where a report gives its passes' range, the app's whole range is the better one. "
                    }
                    <a href={links::results()}>"Read every report."</a>
                </p>
                if !TRAILING.is_empty() {
                    <div class={Scroll} tabindex="0" role="region" aria-label="Where Corten trails">
                        <table class={(Results, Groups)} aria-label="Where Corten trails">
                            <thead>
                                <tr>
                                    <th scope="col">"Group and case"</th>
                                    <th scope="col">"Medians"</th>
                                </tr>
                            </thead>
                            <tbody>
                                for [group, case, column, ours, ahead] in trailing() {
                                    <tr>
                                        <th scope="row">
                                            {group}
                                            <span class={Measured}>{case}</span>
                                        </th>
                                        <td>{column} ": Corten " {ours} "; ahead, " {ahead}</td>
                                    </tr>
                                }
                            </tbody>
                        </table>
                    </div>
                }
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
        let (version, date) = newest().expect("CHANGELOG.md records a release");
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
        for group in &GROUPS {
            for number in numbers(group.corten) {
                let (report, dir) = (group.workload.report(), group.workload.dir());
                assert!(reported(report, &number), "{dir}'s report has no {number}: {}", group.corten);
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

    /// A cell's lowest, median and highest reading: `2.2 [2.0–2.5] (4/5)`, `2.2 [2.0-2.5]`,
    /// `2.2 [2.0, 2.5]` and `2.0/2.2/2.5` are 2.0, 2.2 and 2.5, and a cell with no range is its one
    /// number three times. A cell with no number (`passed`, `240/240`) or an unverified one has none.
    fn reading(cell: &str) -> Option<[f64; 3]> {
        let number = |text: &str| text.trim().replace(',', "").parse::<f64>().ok();
        if cell.contains("unverified") {
            return None;
        }
        if let Some((median, rest)) = cell.split_once('[') {
            let range = rest.split_once(']')?.0;
            let (low, high) = ["–", ", ", "-"].iter().find_map(|between| range.split_once(between))?;
            return Some([number(low)?, number(median)?, number(high)?]);
        }
        if let [low, median, high] = cell.split('/').collect::<Vec<_>>()[..] {
            return Some([number(low)?, number(median)?, number(high)?]);
        }
        number(cell.split_whitespace().next()?).map(|one| [one; 3])
    }

    /// A cell's median, not a number where it has none.
    fn first(cell: &str) -> f64 {
        reading(cell).map_or(f64::NAN, |[_, median, _]| median)
    }

    /// The lowest and highest a cell gives.
    fn ends(cell: &str) -> (f64, f64) {
        reading(cell).map_or((f64::NAN, f64::NAN), |[low, _, high]| (low, high))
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

    /// Whether more of a report's column is better, or nothing where it compares no app: the load or
    /// the host sets it, another column says it, or it lists which passes and not how many.
    fn more_is_better(column: &str) -> Option<bool> {
        match column {
            "req/s"
            | "Memory page successful req/s"
            | "HTTP page successful req/s"
            | "Successful req/s median [min, max]"
            | "Successful req/s min/median/max"
            | "Requests/CPU-second"
            | "req/CPU-s"
            | "Delivered/s"
            | "Clients back" => Some(true),
            "First 200 from container start ms"
            | "Successful request ms"
            | "p50 ms"
            | "p95 ms"
            | "p99 ms"
            | "Delay p50 ms"
            | "Delay p99 ms"
            | "Half back ms"
            | "All back ms"
            | "Mount-ready (ms)"
            | "Create 1000 rows (ms)"
            | "CPU us/request"
            | "CPU µs per delivery"
            | "Steady MiB"
            | "Peak MiB"
            | "Memory MiB"
            | "KiB per connection"
            | "Failed"
            | "Failed %"
            | "Failed publishes"
            | "Failed requests (all loads)"
            | "Failed requests median [min, max]"
            | "Failed requests min/median/max"
            | "Drops median [min, max]"
            | "Dropped"
            | "Missed"
            | "Missed per client"
            | "Other"
            | "Repeated"
            | "Unsupported" => Some(false),
            "App CPU %"
            | "Attempted req/s median [min, max]"
            | "Busiest load thread %"
            | "CPU %"
            | "Failed passes"
            | "Fixture ops/s"
            | "HTTP-upstream ops/s"
            | "Missing/incomplete passes"
            | "Passed / failed / requested passes"
            | "Requests min/median/max"
            | "Upstream CPU %"
            | "Verified passes" => None,
            _ => panic!("say whether more of a report's {column:?} is better"),
        }
    }

    /// A cell where another app did better than Corten: Corten's median, and each app ahead with its
    /// own.
    struct Behind {
        case: String,
        column: String,
        ours: f64,
        ahead: Vec<(String, f64)>,
    }

    /// Every such cell of a report. An app is ahead when its whole range is, so one whose range meets
    /// Corten's is not, and one that failed the case is not; Corten's own row counts, failed or not.
    /// Requests come at a set rate in a fixed phase, so there only a whole request a second counts.
    fn behind_corten(report: &str) -> Vec<Behind> {
        let mut behind = Vec::new();
        for (heading, heads, rows) in tables(report) {
            if !["Adapter", "App", "Framework"].contains(&heads[0].as_str()) {
                continue;
            }
            // A table with a row for each app and case names the case in the columns after the app.
            let named = |head: &&String| ["Case", "Payload / source", "Phase", "Profile"].contains(&head.as_str());
            let of = 1 + heads[1..].iter().take_while(named).count();
            for ours in rows.iter().filter(|row| ["corten", "Fail: corten"].contains(&row[0].as_str())) {
                let mut case = vec![heading.as_str()];
                case.extend(ours[1..of].iter().map(String::as_str));
                let case = case.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" / ");
                let fixed = case.contains(" / Fixed ") || case.ends_with(" / fixed");
                for (at, head) in heads.iter().enumerate().skip(of) {
                    let Some([our_low, median, our_high]) = reading(&ours[at]) else { continue };
                    let Some(more) = more_is_better(head) else { continue };
                    let whole = |n: f64| if fixed && head.contains("req/s") { n.round() } else { n };
                    let ahead: Vec<(String, f64)> = rows
                        .iter()
                        .filter(|row| row[0] != "corten" && !row[0].starts_with("Fail:") && row[1..of] == ours[1..of])
                        .filter_map(|row| Some((row, reading(&row[at])?)))
                        .filter(
                            |(_, [low, _, high])| {
                                if more { whole(*low) > whole(our_high) } else { whole(*high) < whole(our_low) }
                            },
                        )
                        .map(|(row, [_, theirs, _])| (row[0].clone(), theirs))
                        .collect();
                    if !ahead.is_empty() {
                        behind.push(Behind { case: case.clone(), column: head.clone(), ours: median, ahead });
                    }
                }
            }
        }
        behind
    }

    /// An app of a report as the certificate names it.
    fn named(app: &str) -> &'static str {
        match app {
            "aspnet" => "ASP.NET",
            "aspnet-aot" => "ASP.NET (Native AOT)",
            "axum-maud" => "axum + Maud",
            "django" => "Django",
            "drogon" => "Drogon",
            "express" => "Express",
            "fastapi" => "FastAPI",
            "gin" => "Gin",
            "leptos" => "Leptos",
            "ntex" => "ntex",
            "nextjs" => "Next.js",
            "phoenix" => "Phoenix",
            "proa" => "Proa",
            "rails" => "Rails",
            "remix" => "Remix",
            "laravel" => "Laravel",
            "react" => "React",
            "solid" => "Solid",
            "spring" => "Spring",
            "svelte" => "Svelte",
            "topcoat" => "Topcoat",
            "vue" => "Vue",
            _ => panic!("say how the certificate names {app}"),
        }
    }

    /// Holds a committed file to `text`, given what it has now. One that differs is rewritten, and the
    /// test fails until the new one is committed, as `corten::types::Types::sync` does.
    fn sync(file: &str, text: impl FnOnce(&str) -> String) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let was = std::fs::read_to_string(&path).expect("the file").replace("\r\n", "\n");
        let now = text(&was);
        if was != now {
            std::fs::write(&path, now).expect("write the file");
            panic!("{file} was behind the certificate or the reports and has been rewritten: commit it");
        }
    }

    /// The README's table is the certificate's: the same runs and the same words.
    #[test]
    fn the_readme_says_what_the_certificate_says() {
        sync("../../README.md", |readme| {
            let (start, end) = ("<!-- Workload results -->\n", "<!-- End workload results -->");
            let (before, rest) = readme.split_once(start).expect("the table's start");
            let (_, after) = rest.split_once(end).expect("the table's end");
            let mut table = "\n| Group | Run | Corten's result |\n|---|---|---|\n".to_string();
            for group in &GROUPS {
                let (run, dir) = (group.run, group.workload.dir());
                table += &format!(
                    "| [{}](bench/results/{dir}/report.md) | {}, {} | {} |\n",
                    group.name, run.date, run.host, group.corten
                );
            }
            format!("{before}{start}{table}\n{end}{after}")
        });
    }

    /// A median as the certificate gives one: `2,401`, `170`, `12.97`, `9.2`.
    fn short(n: f64) -> String {
        if n >= 100.0 {
            return grouped(n.round() as u32);
        }
        format!("{n:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
    }

    /// The certificate names every cell where Corten trails, and every app ahead there.
    #[test]
    fn where_corten_trails_is_the_reports() {
        let mut text = String::new();
        for group in &GROUPS {
            for Behind { case, column, ours, ahead } in behind_corten(group.workload.report()) {
                let ahead: Vec<String> = ahead.iter().map(|(app, theirs)| format!("{} {}", named(app), short(*theirs))).collect();
                text += &format!("{}\t{case}\t{column}\t{}\t{}\n", group.name, short(ours), ahead.join(", "));
            }
        }
        sync("src/trailing.tsv", |_| text);
        assert_eq!(trailing().count(), TRAILING.lines().count());
    }

    #[test]
    fn an_app_is_ahead_when_its_whole_range_is() {
        let ahead = |report: &str| -> Vec<(String, String, Vec<String>)> {
            let apps = |apps: Vec<(String, f64)>| apps.into_iter().map(|(app, _)| app).collect();
            behind_corten(report).into_iter().map(|cell| (cell.case, cell.column, apps(cell.ahead))).collect()
        };
        let cell = |case: &str, column: &str, app: &str| (case.to_string(), column.to_string(), vec![app.to_string()]);
        let table = "### A / 64-user closed loop\n\n| Framework | req/s | p95 ms | CPU % |\n|---|---|---|---|\n| corten | 10 [9-11] | 2.0 | 99 |\n| gin | 12 | 1.5 [1-1.9] | 80 |\n| Fail: rails | 90 | 0.1 | 1 |\n| leptos | 11.5 [10.5-12] | 3.0 | 70 |";
        let case = "A / 64-user closed loop";
        assert_eq!(ahead(table), [cell(case, "req/s", "gin"), cell(case, "p95 ms", "gin")]);
        let paced = "### A / Fixed 150 req/s\n\n| Framework | req/s |\n|---|---|\n| corten | 150.00 |\n| gin | 150.01 |";
        assert!(ahead(paced).is_empty());
        assert_eq!(ahead(&paced.replace("150.00", "148.90")).len(), 1);
        let passes = "| Adapter | Memory MiB |\n|---|---|\n| corten | 20 [18–22] |\n| gin | 17 [16–18] |\n| leptos | 16 [15–17] (4/5) |\n| rails | failed |";
        assert_eq!(ahead(passes), [cell("", "Memory MiB", "leptos")]);
        let cases = "| App | Case | Phase | Successful req/s min/median/max |\n|---|---|---|---|\n| corten | v1 | sat64 | 9/10/11 |\n| corten | v2 | sat64 | 9/10/11 |\n| gin | v1 | sat64 | 11/12/13 |\n| gin | v2 | sat64 | 12/13/14 |";
        assert_eq!(ahead(cases), [cell("v2 / sat64", "Successful req/s min/median/max", "gin")]);
        let fixed = "| App | Case | Phase | Successful req/s min/median/max |\n|---|---|---|---|\n| corten | v1 | fixed | 150.00/150.00/150.00 |\n| gin | v1 | fixed | 150.01/150.01/150.02 |";
        assert!(ahead(fixed).is_empty());
        assert_eq!(ahead(&fixed.replace("fixed", "sat64")).len(), 1);
        let failed = "| Framework | p95 ms | Failed % |\n|---|---|---|\n| Fail: corten | 2.0 [1-3] | 3.57 [2.60-4.31] |\n| gin | 2.5 [2-3] | 0.00 [0.00-0.00] |";
        assert_eq!(ahead(failed), [cell("", "Failed %", "gin")]);
        assert_eq!(reading("45,595 [44,871, 45,739] (3/3)"), Some([44871.0, 45595.0, 45739.0]));
        assert_eq!((reading("24/24"), reading("passed"), reading("12 unverified")), (None, None, None));
        assert_eq!([2401.4, 170.0, 12.97, 9.2, 0.0].map(short), ["2,401", "170", "12.97", "9.2", "0"]);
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

        let marketplace = Workload::LocalizedMarketplace.report();
        for (work, kind) in [("Rotating pages (en-US/fr-FR/de-DE)", "HTML"), ("Locale-neutral JSON", "JSON")] {
            for (source, from) in [("Memory", "from memory"), ("HTTP", "over HTTP")] {
                let heading = format!("{work} / {source} source · Browser offer / 64-user closed loop");
                let (next, ours, theirs) = top_two(&ranked(marketplace, &heading, "req/s", true), 0);
                let written = format!("{kind} {from} {ours} against {}'s {theirs}", named(&next));
                assert!(said(Workload::LocalizedMarketplace).contains(&written), "{written}");
            }
        }
        let mut failed: Vec<&str> =
            marketplace.lines().filter_map(|line| Some(named(line.strip_prefix("| Fail: ")?.split_once(" |")?.0))).collect();
        failed.sort_unstable();
        failed.dedup();
        let failed = if failed.is_empty() { "none".to_string() } else { failed.join(", ") };
        let written = format!("Failed a load profile: {failed}.");
        assert!(said(Workload::LocalizedMarketplace).ends_with(&written), "{written}");

        let json = Workload::JsonApi.report();
        let cases = [("catalog-v1", "fixture"), ("marketplace-v2", "fixture"), ("catalog-v1", "api"), ("marketplace-v2", "api")];
        for (payload, source) in cases {
            let mut rates: Vec<(String, f64)> = json
                .lines()
                .filter(|line| line.starts_with("| "))
                .map(cells)
                .filter(|row| row.len() > 4 && row[1] == format!("{payload} / {source}") && !row[4].contains("unverified"))
                .map(|row| (row[0].clone(), first(&row[4])))
                .collect();
            rates.sort_by(|a, b| b.1.total_cmp(&a.1));
            let (next, ours, theirs) = top_two(&rates, 0);
            let unit = if (payload, source) == ("catalog-v1", "fixture") { " requests a second" } else { "" };
            let written = format!("{payload} {ours}{unit} against {}'s {theirs}", named(&next));
            assert!(said(Workload::JsonApi).contains(&written), "{written}");
        }
        let (_, _, outcomes) = tables(json).into_iter().find(|(_, heads, _)| heads[1] == "Case").expect("JSON API outcomes");
        assert_eq!(outcomes.len(), 120);
        let failed: Vec<_> = outcomes.iter().filter(|row| row[3] != "none" || row[4] != "none" || row[6] != "0/0/0").collect();
        assert_eq!(failed.len(), 1, "unexpected failed JSON API outcomes: {failed:?}");
        assert_eq!(
            (&failed[0][0], &failed[0][1], &failed[0][2], &failed[0][3], &failed[0][6]),
            (
                &"fastapi".to_string(),
                &"catalog-v1-api-neutral-json".to_string(),
                &"sat256".to_string(),
                &"1,2,3".to_string(),
                &"1/1/1".to_string()
            )
        );
        let lost = |app: &str| -> f64 { rows_of(json, app).filter(|row| row.len() == 11).map(|row| first(&row[10])).sum() };
        assert_eq!((lost("drogon"), lost("fastapi")), (0.0, 3.0));
        assert!(said(Workload::JsonApi).contains("Corten had no failed requests; FastAPI recorded three failures"));

        // Client Heavy: who mounted and who created rows fastest.
        let mount = ranked(Workload::ClientHeavy.report(), "", "Mount-ready (ms)", false);
        assert_eq!((mount[0].0.as_str(), mount[1].0.as_str()), ("svelte", "corten"));
        assert!(said(Workload::ClientHeavy).contains(&format!(
            "Svelte had the lowest mount-ready time at {:.1} ms against Corten's {:.1} ms",
            mount[0].1, mount[1].1
        )));
        let rows = ranked(Workload::ClientHeavy.report(), "", "Create 1000 rows (ms)", false);
        assert_eq!((rows[0].0.as_str(), rows[1].0.as_str()), ("corten", "solid"));
        assert!(
            said(Workload::ClientHeavy)
                .contains(&format!("created 1000 rows in {:.1} ms against Solid's {:.1} ms", rows[0].1, rows[1].1))
        );

        // Live Delivery at 10,000 clients: report medians, and rank only non-overlapping ranges.
        let live = |heading: &str, app: &str, column: &str| {
            let (_, heads, rows) = tables(Workload::LiveDelivery.report())
                .into_iter()
                .find(|(under, heads, _)| under == heading && heads.iter().any(|head| head == column))
                .expect("the table");
            let at = heads.iter().position(|head| head == column).expect("the column");
            rows.iter().find(|row| row[0] == app).expect("the app's row")[at].clone()
        };
        let (many, burst) = ("10,000 clients", "Every client reconnects at once");
        let [ours, leptos, gin] = ["corten", "leptos", "gin"].map(|app| live(many, app, "Delay p99 ms"));
        let [mib, drogon] = ["corten", "drogon"].map(|app| live(many, app, "Memory MiB"));
        assert!(ends(&mib).1 < ends(&drogon).0, "{mib}; {drogon}");
        let [back, next] = ["corten", "leptos"].map(|app| live(burst, app, "All back ms"));
        assert!(ends(&back).1 < ends(&next).0, "{back}; {next}");
        assert_eq!(ends(&live(burst, "corten", "Missed per client")), (0.0, 0.0));
        let whole = |cell: &str| grouped(first(cell) as u32);
        let written = format!(
            "{} updates delivered a second of the 100,000 sent, with median p99 delay of {:.1} ms (Leptos {:.1}; Gin {:.1}), and {} MiB (Drogon {}). When every client dropped at once, all were back in {} ms with nothing missed (Leptos {} ms). These are medians of five passes; overlapping ranges are not rankings",
            whole(&live(many, "corten", "Delivered/s")),
            first(&ours),
            first(&leptos),
            first(&gin),
            first(&mib),
            first(&drogon),
            whole(&back),
            whole(&next)
        );
        assert!(said(Workload::LiveDelivery).contains(&written), "{written}");
        assert!(Workload::LiveDelivery.report().contains("\n5 passes, each with a fresh container"));

        let recoverable = Workload::RecoverableLive.report();
        assert!(recoverable.contains("Every app passed every journey."));
        let (_, _, apps) = tables(recoverable).remove(0);
        assert_eq!((apps.len(), apps.iter().filter(|row| row[1] == "Pass").count()), (7, 7));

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
}
