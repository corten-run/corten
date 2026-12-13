//! Addresses outside the app. Each is a `Uri`, not text, so no view writes one as a string.
use corten::http::Uri;

pub fn repository() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten")
}

pub fn getting_started() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/docs/guide/getting-started.md")
}

pub fn guides() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/docs/guide")
}

pub fn examples() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples")
}

/// The example to read first: a watchlist with live prices.
pub fn watchlist() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/watchlist")
}

/// A store with every production module on.
pub fn card_market() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/card-market")
}

/// Signed-in people acting on shared data, with SQLite.
pub fn auction_room() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/auction-room")
}

pub fn deploying() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md")
}

/// Where the method and every round's full table are.
pub fn performance() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/docs/performance.md")
}

/// The index of the workload groups' published runs.
pub fn results() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/bench/results/README.md")
}

/// A workload group's published report, by the group's directory under `bench/results/`; the
/// index for a directory it does not know (a test holds every group of the certificate to one).
pub fn report(group: &str) -> Uri {
    Uri::from_static(match group {
        "catalog-page" => "https://github.com/corten-run/corten/blob/main/bench/results/catalog-page/report.md",
        "localized-marketplace" => "https://github.com/corten-run/corten/blob/main/bench/results/localized-marketplace/report.md",
        "hardening" => "https://github.com/corten-run/corten/blob/main/bench/results/hardening/report.md",
        "json-api" => "https://github.com/corten-run/corten/blob/main/bench/results/json-api/report.md",
        "mixed-production" => "https://github.com/corten-run/corten/blob/main/bench/results/mixed-production/report.md",
        "fullstack-browser" => "https://github.com/corten-run/corten/blob/main/bench/results/fullstack-browser/report.md",
        "client-heavy" => "https://github.com/corten-run/corten/blob/main/bench/results/client-heavy/report.md",
        "live-delivery" => "https://github.com/corten-run/corten/blob/main/bench/results/live-delivery/report.md",
        "recoverable-live" => "https://github.com/corten-run/corten/blob/main/bench/results/recoverable-live/report.md",
        _ => "https://github.com/corten-run/corten/blob/main/bench/results/README.md",
    })
}

/// The fix that the JSON API's latest verified run predates.
pub fn json_upstream_cost() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/issues/3130")
}

/// Why the JSON API's run after it could not verify its HTTP-upstream timing.
pub fn json_upstream_unverified() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/issues/3253")
}

pub fn changelog() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/CHANGELOG.md")
}

pub fn license() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/LICENSE")
}

pub fn security() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/blob/main/SECURITY.md")
}

/// Who Corten is built for, as the README links it.
pub fn chase_sets() -> Uri {
    Uri::from_static("https://chasesets.com")
}
