//! The measurements, laid out as a mill test certificate. The latest run of each workload group
//! comes first, with every number held to its published report in `bench/results/`.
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

const SHARED_RUN: Run = Run { measures: "", commit: "12de6b2574ff", date: "2026-12-13", host: "c-8" };
const NIGHTLY_RUN: Run = Run { measures: "", commit: "57a2267bc726", date: "2026-12-17", host: "c-8" };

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
        "In Client Heavy, Solid created 1000 rows in 53.6 ms against Corten's 54.2 ms.",
        &[("", "Create 1000 rows (ms)", "Solid created 1000 rows", &["solid"])],
    ),
];

pub const MEASURED: [(&str, &str); 6] = [
    ("Item pages rendered from memory", "20,705 a second, 47 µs of CPU each"),
    ("The same item as JSON", "26,385 a second"),
    ("Memory after the first request", "1.3 MiB"),
    ("JavaScript the item page loaded", "14.1 KB (gzip)"),
    ("Interactive on a throttled phone, on desktop", "468 ms, 59 ms"),
    ("Taking over 1,000 server-rendered rows", "10.2 ms, 101 bytes of memory per row"),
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
    data.extend(MEASURED.iter().flat_map(|&(what, result)| [what, result]));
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
                    for (_, said, _) in TRAILING { {said} " " }
                    "The reports contain every compared column; live groups ran once at each fan-out level, so small gaps are not conclusive."
                </p>
            </section>
        </article>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const README: &str = include_str!("../../../README.md");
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
            assert_eq!(
                (row[1].as_str(), row[2].as_str(), row[3].as_str()),
                (run.measures, format!("`{}`", run.commit).as_str(), run.date)
            );
            let report = group.workload.report();
            assert!(report.contains(&format!("Measured commit: `{}", run.commit)));
            assert!(report.contains(&format!("Host: `{}`", run.host)));
            assert!(report.contains(&format!("Started (UTC): {}T", run.date)));
        }
        assert_eq!(runs().iter().map(|run| run.2).sum::<usize>(), GROUPS.len());
    }

    fn numbers(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_ascii_digit() && c != ',' && c != '.')
            .filter(|part| !part.is_empty() && part.bytes().any(|byte| byte.is_ascii_digit()))
            .map(str::to_string)
            .collect()
    }
    fn reported(report: &str, said: &str) -> bool {
        let decimals = said.split_once('.').map_or(0, |(_, after)| after.len()) as i32;
        let scale = 10f64.powi(decimals);
        let Ok(want) = said.replace(',', "").parse::<f64>() else { return false };
        report
            .replace(',', "")
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .filter_map(|token| token.parse::<f64>().ok())
            .any(|number| (number * scale).round() == (want * scale).round())
    }

    #[test]
    fn every_current_number_is_in_its_source() {
        for group in &GROUPS {
            for number in numbers(group.corten) {
                assert!(reported(group.workload.report(), &number), "{} has no {number}", group.name);
            }
        }
        for (workload, said, _) in TRAILING {
            for number in numbers(said) {
                assert!(reported(workload.report(), &number), "{} has no {number}", workload.dir());
            }
        }
        for (what, result) in MEASURED {
            assert!(README.contains(&format!("| {what} | {result} |")));
        }
    }
}
