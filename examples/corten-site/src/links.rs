//! Addresses outside the app. Each is a `Uri`, not text, so no view writes one as a string.
use corten::http::Uri;

use crate::cert::Workload;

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

pub fn watchlist_live() -> Uri {
    Uri::from_static("https://watchlist.corten.run/")
}

/// A store with every production module on.
pub fn card_market() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/card-market")
}

pub fn card_market_live() -> Uri {
    Uri::from_static("https://card-market.corten.run/")
}

pub fn seller_desk() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/seller-desk")
}

pub fn seller_desk_live() -> Uri {
    Uri::from_static("https://seller-desk.corten.run/")
}

pub fn deck_builder() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/deck-builder")
}

pub fn deck_builder_live() -> Uri {
    Uri::from_static("https://deck-builder.corten.run/")
}

pub fn ui_gallery() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/ui-gallery")
}

pub fn ui_gallery_live() -> Uri {
    Uri::from_static("https://ui-gallery.corten.run/")
}

/// Signed-in people acting on shared data, with SQLite.
pub fn auction_room() -> Uri {
    Uri::from_static("https://github.com/corten-run/corten/tree/main/examples/auction-room")
}

pub fn auction_room_live() -> Uri {
    Uri::from_static("https://auction-room.corten.run/")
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

/// A workload group's published report (a test holds each to the group's directory).
pub fn report(workload: Workload) -> Uri {
    Uri::from_static(match workload {
        Workload::CatalogPage => "https://github.com/corten-run/corten/blob/main/bench/results/catalog-page/report.md",
        Workload::LocalizedMarketplace => {
            "https://github.com/corten-run/corten/blob/main/bench/results/localized-marketplace/report.md"
        }
        Workload::Hardening => "https://github.com/corten-run/corten/blob/main/bench/results/hardening/report.md",
        Workload::JsonApi => "https://github.com/corten-run/corten/blob/main/bench/results/json-api/report.md",
        Workload::MixedProduction => "https://github.com/corten-run/corten/blob/main/bench/results/mixed-production/report.md",
        Workload::FullstackBrowser => "https://github.com/corten-run/corten/blob/main/bench/results/fullstack-browser/report.md",
        Workload::ClientHeavy => "https://github.com/corten-run/corten/blob/main/bench/results/client-heavy/report.md",
        Workload::LiveDelivery => "https://github.com/corten-run/corten/blob/main/bench/results/live-delivery/report.md",
        Workload::RecoverableLive => "https://github.com/corten-run/corten/blob/main/bench/results/recoverable-live/report.md",
    })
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
