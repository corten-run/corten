//! The app's views. Each component's stylesheet and script are next to it in `views/`.
use corten::{Component, prelude::*};

use std::sync::Arc;

use crate::{grading, model::ItemView, routes, source::Shelf, text::Msg, theme};

corten::assets::embed! {
    /// The files in `static/`, compiled into the program: `Static::STYLE_CSS` is `static/style.css`.
    pub struct Static = "static";
}

mod alert;
mod condition_guide;
mod item_app;
mod item_card;
mod item_detail;
mod item_list;
mod listing_sort;
mod offer_list;
mod price;
mod site_header;

pub use alert::{AlertForm, AlertFormView, AlertMessage};
pub use condition_guide::ConditionGuide;
pub use item_app::{ITEM_APP, item_app_document};
pub use item_card::ItemCard;
pub use item_detail::{ItemDetail, ItemPage};
pub use item_list::ItemList;
pub use listing_sort::ListingSort;
pub use offer_list::{ItemQuery, MoreOffers, OfferList, Shown};
pub use price::Price;
pub use site_header::SiteHeader;

/// Every component with a script or a stylesheet, tokens first: for `App::components` and the
/// generated types.
pub const COMPONENTS: &[Component] = &[theme::TOKENS, SiteHeader, ItemDetail, AlertForm, Price, ItemList, ItemCard, ListingSort];

/// The page for a failed request (`App::error_page`), in the layout; under `corten dev` it shows
/// the error. The PWA's offline page is `Failure::Offline`.
pub async fn error_page(failure: Failure, req: Req) -> HtmlResult {
    let t: Msg = req.t();
    let (title, text) = match failure {
        Failure::NotFound => (t.error_not_found(), t.error_not_found_text()),
        Failure::TimedOut | Failure::Offline | Failure::Unidentified { .. } => {
            (t.error_unavailable(), t.error_unavailable_text())
        }
        Failure::WrongMethod
        | Failure::UnknownMethod
        | Failure::CrossSite
        | Failure::Refused { .. }
        | Failure::Rejected { .. }
        | Failure::Failed { .. }
        | Failure::Panicked { .. } => (t.error_failed(), t.error_failed_text()),
    };
    req.page(html! {
        <Layout req={&req} title={title} head="">
            <h1>{title}</h1>
            <p>{text}</p>
            <p><a href={routes::Home}>{t.error_home()}</a></p>
            if let Some(detail) = failure.detail() {
                <pre>{detail}</pre>
            }
        </Layout>
    })
}

pub fn category<'a>(req: &'a Req, t: Msg, title: &'a str, items: &'a [Arc<ItemView>]) -> impl Render + 'a {
    html! {
        <h1>{title}</h1>
        if !items.is_empty() { <ItemList req={req} t={t} shelf={Shelf::Items(items)} /> }
        <p><a href={grading::Grading}>{t.grading_title()}</a></p>
        <p><a href={routes::Home}>{t.category_back()}</a></p>
    }
}

/// The document around a page another site frames: the app's stylesheet and the page alone, with
/// no header, and its links open in the framing page's tab (`<base target="_top">`), so a hover
/// does not prefetch them (`data-no-prefetch`).
#[component]
pub fn Framed(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <base target="_top">
                <link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}>
                <title>{title}" | Card Market"</title>
                <Corten />
            </head>
            <body>
                <main data-no-prefetch>{children}</main>
            </body>
        </html>
    }
}

/// The document around every page: `title`, the page's own `head` tags and the page itself
/// (`children`). A client navigation gets only the title, the head tags and `<main>`'s children.
/// The app's stylesheet comes before `<Corten />`, which links the components' stylesheet, so a
/// component's rules win ties with element defaults.
#[component]
pub fn Layout(req: &Req, title: &str, head: impl Render, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}>
                <link rel="icon" type="image/svg+xml" href={req.asset(Static::FAVICON_SVG)}>
                <title>{title}" | Card Market"</title>
                {head}
                <Corten />
                <script type="module" src={req.asset(Static::APP_JS)}></script>
            </head>
            <body>
                <SiteHeader />
                <main>{children}</main>
            </body>
        </html>
    }
}
