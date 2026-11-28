//! corten-ui's components on one page: a seller's draft listing for one card.
//!
//! | Route | |
//! |---|---|
//! | `GET /?tab=offers` | the gallery, with that tab selected |
//! | `GET /?sale=last` | the gallery with the last sale's sheet open beside it |
//! | `POST /` | the listing form, the page's own: a patch with JavaScript, the page without; refused (422) when it ships nowhere or takes offers with no lowest one |
//! | `POST /?do=archive`, `POST /?do=watch` | the menu's form actions, posts of the draft's own (`post(archive) = ..`): archive the draft, watch the card, then back to the view the draft was on |
//! | `POST /?do=save` | saving the draft, answered with a toast; without JavaScript, back to the view of the draft it was on, whose toaster says it (`req.redirect_with_notice`) |
//! | `POST /?do=publish` | publishing the draft: refused (409, the card sold meanwhile), answered with a failed toast |
//! | `POST /?do=rename` | the rename dialog's form: refused (no name, or the other draft's, which the form's own message says in `FormAlert`), the dialog drawn open; else back to the view of the draft it was on, whose toaster says it was renamed (`req.redirect_with_notice`) |
//! | `GET /help`, `POST /help` | the menu's link, with plain number inputs showing a precise discount and checking exclusive ends |
//! | `GET /orders?page=2` | the seller's orders, a page of them: the kit's other components |
//! | `POST /orders/settings` | the shipping settings: back to the orders, whose toaster says they were saved |
use corten::{Component, Refusal, form::HintId, i18n::Currency, prelude::*, route::FromUrl};
use std::time::{Duration, SystemTime};

use corten_ui::{Number, NumberField, Toast, Toaster};

use crate::gallery::{
    CARD, Condition, Gallery, MarketTab, MenuResult, OrderResult, Period, Pricing, Region, RenameDialog, Sale, SalesPage, Times,
};
use crate::orders::{Orders, PAGES, PAYOUTS, SettingsForm};
use crate::ui::{
    button::{Button, ButtonSize, ButtonVariant},
    nav_bar::{NavActions, NavBar, NavBrand, NavSections},
    stepper::Stepper,
    toasts::Toasts,
};

corten::i18n::messages! {
    /// The gallery's text: one locale, for formatted values and messages with arguments.
    pub struct Msg { "en" => "locales/en.json" }
}

/// How far the best offer's expiry is ahead of each page, and the listing behind it.
pub const EXPIRES_IN: Duration = Duration::from_secs(90);
pub const LISTED_AGO: Duration = Duration::from_secs(3 * 3600 + 5 * 60);
/// When the draft was created, after the Unix epoch: 2026-03-22T15:04:05Z, written in the
/// visitor's zone.
pub const CREATED: Duration = Duration::from_secs(1_774_191_845);

corten::assets::embed! {
    /// The files in `static/`, compiled into the program: `Static::STYLE_CSS` is `static/style.css`.
    pub struct Static = "static";
}

/// Every URL the gallery serves and links to, with the handlers that serve it. Every write on the
/// draft is the draft's own, so it posts to the draft's address: the listing as its `post`, the
/// others as its named posts (`post(save) = ..`, sent with `do=save`), each of which reads the
/// view the draft was drawn at and sends the browser back to it once done.
#[corten::routes]
pub mod url {
    #[derive(Clone, Copy)]
    #[route(
        "/",
        get = home,
        post = sell,
        post(save) = save,
        post(publish) = publish,
        post(rename) = rename,
        post(archive) = archive,
        post(watch) = watch
    )]
    pub struct Home {
        pub tab: Option<crate::gallery::MarketTab>,
        pub sale: Option<crate::gallery::Sale>,
        pub period: Option<crate::gallery::Period>,
        pub sold: Option<crate::gallery::SoldBy>,
        pub sales: Option<crate::gallery::SalesPage>,
    }

    #[route("/help", get = help, post = check_bounds)]
    pub struct Help;

    #[route("/orders", get = orders)]
    pub struct Orders {
        pub page: Option<usize>,
        pub sort: Option<crate::orders::OrderSort>,
        /// Which payout the payouts card shows, newest first: none is the newest.
        pub payout: Option<usize>,
    }

    #[route("/orders/settings", post = settings)]
    pub struct Settings;

    #[derive(Clone, Copy)]
    #[route(
        "/dialog-draw/{case}", get = crate::dialog_draw::page, patches,
        post(open) = crate::dialog_draw::open, post(draw) = crate::dialog_draw::draw
    )]
    pub struct DialogDraw {
        pub case: crate::dialog_draw::Case,
    }

    #[route("/dialog-draw-live", get = crate::dialog_draw::live)]
    pub struct DialogDrawLive;
}

/// The app's components: the kit's (`ui::COMPONENTS`) are listed before them, corten-ui's after.
pub const COMPONENTS: &[Component] = &[Gallery, crate::gallery::Sku, Orders, crate::dialog_draw::HANDLERS];

pub fn app() -> App {
    App::new(url::router())
        .assets(Static)
        .components(crate::ui::COMPONENTS)
        .components(COMPONENTS)
        .components(corten_ui::COMPONENTS)
        .zoned_dates()
        .error_page(error_page, ())
}

/// No toast: what a page that is not an action's answer gives its layout.
const QUIET: Toast<&str> = Toast { message: None, failed: false };

/// The document around every page, with the toaster: what an answer says (`toast`) or, after a
/// redirect, what the write said (`req.notice()`), which a write's redirect draws again with the
/// rest of the layout.
#[component]
fn Layout<'a>(req: &'a Req, title: &'a str, toast: Toast<&'a str>, children: impl Render) -> impl Document {
    let notice = req.notice();
    let failed = notice.is_none() && toast.failed;
    let message = notice.map(|n| n as &dyn Render).or(toast.message.as_ref().map(|t| t as &dyn Render));
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}>
                <link rel="icon" type="image/svg+xml" href={req.asset(Static::FAVICON_SVG)}>
                <title>{title}</title>
                <Corten />
            </head>
            <body>
                <header class={NavBar {}}>
                    <a class={NavBrand {}} href={DRAFT}>"corten-ui"</a>
                    <nav class={NavSections {}} aria-label="Sections">
                        <a {..req.nav(&DRAFT)}>"Draft"</a>
                        <a {..req.nav(&url::Orders { page: None, sort: None, payout: None })}>"Orders"</a>
                    </nav>
                    <div class={NavActions {}}>
                        <a class={Button { variant: ButtonVariant::Ghost, size: ButtonSize::Sm }} href={url::Help}>"Help"</a>
                    </div>
                </header>
                <main>{children}</main>
                <Toasts>
                    <Toaster
                        close="Dismiss"
                        seconds={2}
                        toast={Toast { message, failed }}
                        failed="That did not go through, and may not have been saved. Check and try again."
                    />
                </Toasts>
            </body>
        </html>
    }
}

/// The page for a failed request (`App::error_page`), in the layout, so a failure keeps the app's
/// design and its way back; under `corten dev` it shows what went wrong.
async fn error_page(failure: Failure, req: Req) -> HtmlResult {
    let (title, text) = match failure {
        Failure::NotFound => ("Not found", "There is nothing at this address."),
        Failure::TimedOut | Failure::Offline | Failure::Unidentified { .. } => {
            ("Not available", "Check your connection and try again.")
        }
        Failure::CrossSite => ("Not allowed", "This request came from another site."),
        Failure::Refused { .. } => ("Not allowed", "You do not have access to this page."),
        Failure::WrongMethod
        | Failure::UnknownMethod
        | Failure::Rejected { .. }
        | Failure::Failed { .. }
        | Failure::Panicked { .. } => ("Something went wrong", "Please try again."),
    };
    req.page(html! {
        <Layout req={&req} title={title} toast={QUIET}>
            <h1>{title}</h1>
            <p>{text}</p>
            <p><a href={DRAFT}>"Back to the draft"</a></p>
            if let Some(detail) = failure.detail() {
                <pre>{detail}</pre>
            }
        </Layout>
    })
}

/// The offer's relative times, as of now.
fn times(req: &Req) -> Times {
    let (t, now): (Msg, _) = (req.t(), SystemTime::now());
    Times { t, now }
}

/// The gallery in the layout.
fn gallery(req: &Req, gallery: Gallery<'_>) -> HtmlResult {
    req.page(Layout { req, title: TITLE, toast: QUIET, children: gallery })
}

const TITLE: &str = "Sell Ashen Drake | corten-ui";

/// The draft, with no tab, period, order or sheet chosen: the bar's links and the steps' current one.
pub const DRAFT: url::Home = url::Home { tab: None, sale: None, period: None, sold: None, sales: None };

/// The listings tab with nothing to report: what each answer below changes one part of
/// (`Gallery { result: &text, ..listings(&req, &none) }`), since every prop is written.
fn listings<'a>(req: &Req, none: &'a Errors) -> Gallery<'a> {
    Gallery {
        tab: MarketTab::Listings,
        period: Period::Month,
        sold: None,
        earlier: false,
        result: "",
        sale: false,
        times: times(req),
        rename: RenameDialog { here: DRAFT, name: "", errors: none },
        qty: 1.into(),
        weight: 0.5.into(),
        discount: Entry::default(),
    }
}

async fn home(req: Req, Params(q): Params<url::Home>) -> HtmlResult {
    let none = Errors::new();
    gallery(&req, at_view(&req, &q, &none))
}

/// The gallery at the view the address names (tab, period, order, sheet), with nothing to report.
fn at_view<'a>(req: &Req, q: &<url::Home as FromUrl>::Params, none: &'a Errors) -> Gallery<'a> {
    Gallery {
        tab: q.tab.unwrap_or(MarketTab::Listings),
        period: q.period.unwrap_or(Period::Month),
        sold: q.sold,
        earlier: q.sales == Some(SalesPage::Earlier),
        sale: q.sale == Some(Sale::Last),
        ..listings(req, none)
    }
}

#[derive(Fields)]
pub struct SellForm {
    /// A count as typed: one that does not read, or is out of `QTY`, is a message, and the form
    /// is drawn again with what was sent.
    pub qty: Entry<u32>,
    /// Money as the reader typed it, read by `t.parse_money`: a refused entry is shown back as is.
    pub price: String,
    pub weight: Entry<f64>,
    /// A percentage off two or more copies, as precise as typed; blank for none.
    pub discount: Entry<f64>,
    /// One of the combo box's options: a word outside them is refused, as a malformed number is.
    pub condition: Condition,
    /// The regions the seller ships to: at least one (`CheckboxGroup`).
    #[serde(default)]
    pub ships: Vec<Region>,
    /// A fixed price, or offers with the lowest offer the seller accepts (`RequiredWhen`).
    pub pricing: Pricing,
    /// Money too, empty unless the listing takes offers.
    #[serde(default)]
    pub floor: String,
}

/// The listing's currency.
pub const USD: Currency = Currency::new("USD");

/// How many copies a listing may offer, and its shipping weight in ounces: the inputs' `min`, `max`
/// and `step`, and the handler's check.
pub const QTY: Bounds<u32> = Bounds::new(1, 10);
pub const WEIGHT: Bounds<f64> = Bounds::new(0.1, 16.0).step(0.1);
const DISCOUNT_MIN: u8 = 0;
const DISCOUNT_MAX: u8 = 100;
/// The discount on two or more copies, in percent: above 0 and below 100, with any decimals. HTML
/// has no exclusive end, so the input hints at 0 and 100 and the handler refuses the ends.
pub const DISCOUNT: Bounds<f64, AnyStep> =
    Bounds::<f64>::any_step(DISCOUNT_MIN as f64, DISCOUNT_MAX as f64).exclusive_min().exclusive_max();

pub fn discount_rule(t: Msg) -> impl Render + std::fmt::Display {
    t.discount_rule(msg::DiscountRule { min: t.number(DISCOUNT_MIN), max: t.number(DISCOUNT_MAX) })
}

/// What a listing that ships nowhere is told, by the browser and by the handler.
pub const NO_REGION: &str = "Choose where you ship.";

/// Listed, or refused when it ships nowhere or takes offers with no lowest one: the browser stops
/// both before sending when its script runs, and this is the check without it.
async fn sell(req: Req, Form(form): Form<SellForm>) -> HtmlResult {
    let f = SellForm::FIELDS;
    let t: Msg = req.t();
    let mut errors = Errors::new();
    let (qty, weight) = (QTY.read(&form.qty), WEIGHT.read(&form.weight));
    if qty.is_none() {
        errors.add(f.qty, format!("List from {} to {} copies.", QTY.min(), QTY.max()));
    }
    if weight.is_none() {
        errors.add(f.weight, format!("Enter a weight from {} to {} oz, in tenths.", WEIGHT.min(), WEIGHT.max()));
    }
    let discount = DISCOUNT.read(&form.discount);
    if discount.is_none() && !form.discount.is_blank() {
        errors.add(f.discount, discount_rule(t).to_string());
    }
    let price = t.parse_money(&form.price, USD);
    if price.is_none() {
        errors.add(f.price, "Enter a price, such as 12.50.");
    }
    if form.ships.is_empty() {
        errors.add(f.ships, NO_REGION);
    }
    if form.pricing == Pricing::Offers && t.parse_money(&form.floor, USD).is_none() {
        errors.add(f.floor, "Enter the lowest offer you accept.");
    }
    if let Some((_, message)) = errors.iter().next() {
        let none = Errors::new();
        // Without the script the form is drawn again, its numbers as they were typed.
        let sent = || Gallery {
            result: message,
            qty: form.qty.clone(),
            weight: form.weight.clone(),
            discount: form.discount.clone(),
            ..listings(&req, &none)
        };
        let page = || async { gallery(&req, sent()) };
        return req.invalid(&errors, OrderResult { text: message }, page).await;
    }
    // Some here: each that does not read is refused above.
    let (qty, weight) = (qty.unwrap_or_default(), weight.unwrap_or_default());
    let condition = form.condition.label();
    // Some here: a price that does not read is refused above.
    let price = price.map(|cents| t.money(cents, USD).to_string()).unwrap_or_default();
    let off = discount.map(|d| format!(", {d}% off two or more")).unwrap_or_default();
    let text = format!("Listed {qty} {condition} {CARD} at {price} each, {weight:.1} oz to ship{off}.");
    let none = Errors::new();
    let page = || async { gallery(&req, Gallery { result: &text, ..listings(&req, &none) }) };
    req.patch_or(OrderResult { text: &text }, page).await
}

/// The draft's address a post was sent from (its view: tab, period, order), which a write sends the
/// browser back to.
fn here(q: &<url::Home as FromUrl>::Params) -> url::Home {
    url::Home { tab: q.tab, sale: q.sale, period: q.period, sold: q.sold, sales: q.sales }
}

/// Answers with a toast as a patch; without JavaScript, sends the browser back to the view of the
/// draft it was on, whose toaster says it once (`req.redirect_with_notice`).
async fn save(req: Req, Params(q): Params<url::Home>) -> HtmlResult {
    const SAVED: &str = "Draft saved.";
    req.patch_or(Toast { message: Some(SAVED), failed: false }, || async { req.redirect_with_notice(&here(&q), SAVED) }).await
}

/// Refuses to publish the draft (409, the card sold meanwhile) with a failed toast: the toaster
/// draws it as a failure and keeps it until it is closed, with or without JavaScript.
async fn publish(req: Req) -> HtmlResult {
    const SOLD: &str = "Not published: the last copy of the card sold while you were editing.";
    let mut sold = Errors::new();
    sold.refuse(Refusal::Conflict, SOLD);
    let none = Errors::new();
    // The refusal's own text, so what a data client reads and what the toast says are one.
    let toast = || Toast { message: sold.form(), failed: true };
    let page = || async { req.page(Layout { req: &req, title: TITLE, toast: toast(), children: listings(&req, &none) }) };
    req.invalid(&sold, toast(), page).await
}

#[derive(Fields)]
pub struct RenameForm {
    pub name: String,
}

/// The name of the seller's other draft, which this one cannot take.
pub const TAKEN: &str = "Holiday lot";

/// A name is required, and not the other draft's: refused, the dialog comes back drawn open with
/// the error, as a patch or in the whole page at the view it was sent from. A taken name is said
/// for the whole form too (`FormAlert`), as it is about the other draft, not about what was typed.
async fn rename(req: Req, Params(q): Params<url::Home>, Form(form): Form<RenameForm>) -> HtmlResult {
    let here = here(&q);
    let name = form.name.trim();
    let f = RenameForm::FIELDS;
    let mut errors = Errors::new();
    if name.is_empty() {
        errors.add(f.name, "Give the draft a name.");
    } else if name.eq_ignore_ascii_case(TAKEN) {
        errors.add_form(format!("Your other draft is named {TAKEN}. Rename that one first, or choose another name."));
        errors.add(f.name, "Choose another name.");
    } else {
        return req.redirect_with_notice(&here, format_args!("Renamed to {name}."));
    }
    let dialog = || RenameDialog { here, name, errors: &errors };
    let page = || async { gallery(&req, Gallery { rename: dialog(), ..at_view(&req, &q, &errors) }) };
    req.invalid(&errors, dialog(), page).await
}

async fn archive(req: Req, Params(q): Params<url::Home>) -> HtmlResult {
    menu_action(req, here(&q), "Archived.").await
}

async fn watch(req: Req, Params(q): Params<url::Home>) -> HtmlResult {
    menu_action(req, here(&q), "Watching.").await
}

/// A menu item's write: its result as a patch, or back to the view the draft was on.
async fn menu_action(req: Req, here: url::Home, text: &'static str) -> HtmlResult {
    req.patch_or(MenuResult { text }, || async { req.redirect(&here) }).await
}

/// A page of the orders: one past the last is the last.
async fn orders(req: Req, Params(q): Params<url::Orders>) -> HtmlResult {
    let page = q.page.unwrap_or(1).clamp(1, PAGES);
    let payout = q.payout.unwrap_or(0).min(PAYOUTS.len() - 1);
    // The avatar takes the address as text.
    let (t, photo) = (req.t(), req.asset(Static::FAVICON_SVG).to_string());
    req.page(html! {
        <Layout req={&req} title="Orders | corten-ui" toast={QUIET}>
            <Orders t={t} page={page} sort={q.sort} payout={payout} photo={&photo} />
        </Layout>
    })
}

/// Saved, back to the orders, whose toaster says so.
async fn settings(req: Req, Form(form): Form<SettingsForm>) -> HtmlResult {
    let (from, days, labels) = (form.warehouse.label(), form.handling.clamp(1, 5), form.labels.label());
    let emails = if form.notify { "on" } else { "off" };
    let note = if form.note.trim().is_empty() { "no note" } else { "your note" };
    req.redirect_with_notice(
        &url::Orders { page: None, sort: None, payout: None },
        format_args!("Saved: ships from {from} in {days} days on {labels} labels with {note}; shipping emails {emails}."),
    )
}

#[derive(Id)]
struct ExampleDiscountId;

#[derive(Id)]
struct ExampleBoundsId;

#[derive(Fields)]
struct ExampleBounds {
    minimum_ratio: Entry<f64>,
    maximum_ratio: Entry<f32>,
    #[serde(default)]
    size: Entry<f64>,
    #[serde(default)]
    portion: Entry<f32>,
    #[serde(default)]
    limit: Entry<f64>,
    #[serde(default)]
    capacity: Entry<f32>,
    #[serde(default)]
    distance: Entry<f64>,
    #[serde(default)]
    quarter: Entry<f64>,
    #[serde(default)]
    offset: Entry<f64>,
    #[serde(default)]
    gauge: Entry<f32>,
}

const SIZE: Bounds<f64> = Bounds::new(0.5, 10.0).step(1.0);
const PORTION: Bounds<f32> = Bounds::new(1e-12, 20.0).step(0.01);
const LIMIT: Bounds<f64> = Bounds::new(1e-12, 0.300000000001).step(0.01);
const CAPACITY: Bounds<f32> = Bounds::new(0.5, 10_000_000.0).step(1.0);
const DISTANCE: Bounds<f64> = Bounds::new(1e12, 1e12 + 0.0094).step(0.001);
const QUARTER: Bounds<f64> = Bounds::new(0.25, 1.23).step(0.5);
const OFFSET: Bounds<f64> = Bounds::new(1e-12, 0.300000000002).step(0.01);
const GAUGE: Bounds<f32> = Bounds::new(0.025, 2_000_000.0).step(0.12);
const MINIMUM_RATIO: Bounds<f64, AnyStep> = Bounds::<f64>::any_step(0.001, 1.0).exclusive_min();
const MAXIMUM_RATIO: Bounds<f32, AnyStep> = Bounds::<f32>::any_step(0.0, 1.0).exclusive_max();

fn minimum_ratio_rule(t: Msg) -> impl Render + std::fmt::Display {
    t.minimum_ratio_rule(msg::MinimumRatioRule { min: MINIMUM_RATIO.min().to_string(), max: MINIMUM_RATIO.max().to_string() })
}

fn maximum_ratio_rule(t: Msg) -> impl Render + std::fmt::Display {
    t.maximum_ratio_rule(msg::MaximumRatioRule { min: MAXIMUM_RATIO.min().to_string(), max: MAXIMUM_RATIO.max().to_string() })
}

async fn help(req: Req) -> HtmlResult {
    let example = ExampleBounds {
        minimum_ratio: 0.002.into(),
        maximum_ratio: 0.5.into(),
        size: 1.5.into(),
        portion: 0.3.into(),
        limit: LIMIT.min().into(),
        capacity: CAPACITY.max().into(),
        distance: DISTANCE.min().into(),
        quarter: QUARTER.min().into(),
        offset: OFFSET.min().into(),
        gauge: (1_000_000.0 + 0.125).into(),
    };
    help_page(&req, RatioExample { t: req.t(), example: &example, errors: None }, "")
}

async fn check_bounds(req: Req, Form(form): Form<ExampleBounds>) -> HtmlResult {
    let f = ExampleBounds::FIELDS;
    let t = req.t();
    let mut errors = Errors::new();
    if MINIMUM_RATIO.read(&form.minimum_ratio).is_none() {
        errors.add(f.minimum_ratio, minimum_ratio_rule(t).to_string());
    }
    if MAXIMUM_RATIO.read(&form.maximum_ratio).is_none() {
        errors.add(f.maximum_ratio, maximum_ratio_rule(t).to_string());
    }
    if !form.size.is_blank() && SIZE.read(&form.size).is_none() {
        errors.add(f.size, format!("Choose a size from {} to {} in steps of {}.", SIZE.min(), SIZE.max(), SIZE.step_size()));
    }
    if !form.portion.is_blank() && PORTION.read(&form.portion).is_none() {
        errors.add(
            f.portion,
            format!("Choose a portion from {} to {} in steps of {}.", PORTION.min(), PORTION.max(), PORTION.step_size()),
        );
    }
    if !form.limit.is_blank() && LIMIT.read(&form.limit).is_none() {
        errors.add(f.limit, "Choose a limit on the stated step grid.".to_owned());
    }
    if !form.capacity.is_blank() && CAPACITY.read(&form.capacity).is_none() {
        errors.add(f.capacity, "Choose a half-unit capacity within the stated bounds.".to_owned());
    }
    if !form.distance.is_blank() && DISTANCE.read(&form.distance).is_none() {
        errors.add(f.distance, "Choose a distance on the stated step grid.".to_owned());
    }
    if !form.quarter.is_blank() && QUARTER.read(&form.quarter).is_none() {
        errors.add(f.quarter, "Choose a quarter size on the stated grid.".to_owned());
    }
    if !form.offset.is_blank() && OFFSET.read(&form.offset).is_none() {
        errors.add(f.offset, "Choose an offset on the stated grid.".to_owned());
    }
    if !form.gauge.is_blank() && GAUGE.read(&form.gauge).is_none() {
        errors.add(f.gauge, "Choose a gauge on the stated grid.".to_owned());
    }
    let valid = errors.is_empty();
    let result = if valid { "Both ratios are in range." } else { "" };
    let view = || RatioExample { t, example: &form, errors: (!valid).then_some(&errors) };
    let patch = html! {
        {view()}
        <OrderResult text={result} />
    };
    let page = || async { help_page(&req, view(), result) };
    if valid { req.patch_or(patch, page).await } else { req.invalid(&errors, patch, page).await }
}

fn help_page(req: &Req, ratios: impl Render, result: &str) -> HtmlResult {
    let f = SellForm::FIELDS;
    let t: Msg = req.t();
    let discount = Entry::from(1e-20);
    req.page(html! {
        <Layout req={req} title="Help | corten-ui" toast={QUIET}>
            <h1>"Listing a card"</h1>
            <p>"A draft is yours until you list it. Each part of the form:"</p>
            <dl>
                <dt>"Price and lowest offer"</dt>
                <dd>
                    "In dollars and cents, as you would write them: 12.50 or $1,299.50. Take offers and buyers can offer less, down to the lowest you set."
                </dd>
                <dt>"Condition"</dt>
                <dd>"Grade the copy you are selling, from Near Mint (as it left the pack) to Damaged. Type to find one."</dd>
                <dt>"Ships to"</dt>
                <dd>"Choose at least one region. Shipping is worked out from the weight you enter."</dd>
                <dt>"Archive and Watch"</dt>
                <dd>"Archiving puts the draft away without listing it. Watching tells you when this card's market low moves."</dd>
            </dl>
            <form method="post" action={DRAFT}>
                <input type="hidden" name={f.qty} value={1}>
                <input type="hidden" name={f.price} value="12.50">
                <input type="hidden" name={f.weight} value={0.5}>
                <input type="hidden" name={f.condition} value={Condition::LightlyPlayed}>
                <input type="hidden" name={f.ships} value={Region::Us}>
                <input type="hidden" name={f.pricing} value={Pricing::Fixed}>
                <label for={ExampleDiscountId}>"Example discount (%)"</label>
                <input
                    type="number"
                    id={ExampleDiscountId}
                    name={f.discount}
                    aria-describedby={HintId(&ExampleDiscountId)}
                    value={DISCOUNT.input_value(&discount)}
                    {..DISCOUNT}
                >
                <p id={HintId(&ExampleDiscountId)}>{discount_rule(t)}</p>
                <button>"Try listing with this discount"</button>
            </form>
            {ratios}
            <p role="status"><OrderResult text={result} /></p>
            <p><a href={url::Home { tab: None, sale: None, period: None, sold: None, sales: None }}>"Back to the draft"</a></p>
        </Layout>
    })
}

#[component]
fn RatioExample<'a>(t: Msg, example: &'a ExampleBounds, errors: Option<&'a Errors>) -> impl Patch {
    let f = ExampleBounds::FIELDS;
    let e = errors.map_or_else(|| Within::none(ExampleBoundsId), |errors| errors.within(ExampleBoundsId));
    html! {
        <form id={ExampleBoundsId} method="post" action={url::Help} data-patch>
            <label for={e.id(f.minimum_ratio)}>"Minimum ratio example"</label>
            <input
                type="number"
                {..e.control(f.minimum_ratio).hint()}
                value={MINIMUM_RATIO.input_value(&example.minimum_ratio)}
                {..MINIMUM_RATIO}
                required
            >
            <p id={HintId(&e.id(f.minimum_ratio))}>{minimum_ratio_rule(t)}</p>
            {e.message(f.minimum_ratio)}
            <label for={e.id(f.maximum_ratio)}>"Maximum ratio example"</label>
            <input
                type="number"
                {..e.control(f.maximum_ratio).hint()}
                value={MAXIMUM_RATIO.input_value(&example.maximum_ratio)}
                {..MAXIMUM_RATIO}
                required
            >
            <p id={HintId(&e.id(f.maximum_ratio))}>{maximum_ratio_rule(t)}</p>
            {e.message(f.maximum_ratio)}
            <label for={e.id(f.size)}>"Example half size (optional)"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.size.clone(),
                        attrs: &e.aria(f.size),
                        ..Number::new(e.id(f.size), f.size, SIZE, "Smaller", "Larger")
                    }}
                />
            </Stepper>
            {e.message(f.size)}
            <label for={e.id(f.portion)}>"Example portion (optional)"</label>
            <input type="number" {..e.control(f.portion)} value={PORTION.input_value(&example.portion)} {..PORTION}>
            {e.message(f.portion)}
            <label for={e.id(f.limit)}>"Example fine limit (optional)"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.limit.clone(), attrs: &e.aria(f.limit),
                        ..Number::new(e.id(f.limit), f.limit, LIMIT, "Lower limit", "Raise limit")
                    }}
                />
            </Stepper>
            {e.message(f.limit)}
            <label for={e.id(f.capacity)}>"Example half-unit capacity (optional)"</label>
            <input type="number" {..e.control(f.capacity)} value={CAPACITY.input_value(&example.capacity)} {..CAPACITY}>
            {e.message(f.capacity)}
            <label for={e.id(f.distance)}>"Example distance (optional)"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.distance.clone(), attrs: &e.aria(f.distance),
                        ..Number::new(e.id(f.distance), f.distance, DISTANCE, "Shorter", "Longer")
                    }}
                />
            </Stepper>
            {e.message(f.distance)}
            <label for={e.id(f.quarter)}>"Example quarter size"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.quarter.clone(), attrs: &e.aria(f.quarter),
                        ..Number::new(e.id(f.quarter), f.quarter, QUARTER, "Smaller quarter", "Larger quarter")
                    }}
                />
            </Stepper>
            {e.message(f.quarter)}
            <label for={e.id(f.offset)}>"Example fine offset"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.offset.clone(), attrs: &e.aria(f.offset),
                        ..Number::new(e.id(f.offset), f.offset, OFFSET, "Lower offset", "Raise offset")
                    }}
                />
            </Stepper>
            {e.message(f.offset)}
            <label for={e.id(f.gauge)}>"Example gauge"</label>
            <Stepper>
                <NumberField
                    field={&Number {
                        value: example.gauge.clone(), attrs: &e.aria(f.gauge),
                        ..Number::new(e.id(f.gauge), f.gauge, GAUGE, "Lower gauge", "Raise gauge")
                    }}
                />
            </Stepper>
            {e.message(f.gauge)}
            <button>"Check the example ratios"</button>
        </form>
    }
}

#[cfg(test)]
mod tests {
    use corten::{
        Local,
        http::StatusCode,
        testing::{Answer, Call, Client, FormBody},
    };

    use super::*;
    use crate::{
        gallery::{Condition, MarketTab, Pricing, Region, Sale, SoldBy},
        orders::{LabelSize, OrderSort, SettingsForm, Warehouse},
    };

    /// The gallery, with nothing in its address.
    const HOME: url::Home = url::Home { tab: None, sale: None, period: None, sold: None, sales: None };

    fn client() -> Client {
        app().test()
    }

    /// A failure is drawn in the layout, with its sections and the way back (`App::error_page`).
    #[tokio::test]
    async fn an_unknown_url_gets_the_error_page_in_the_layout() {
        let missing = client().get(&Local::parse("/nope").unwrap()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let html = missing.text();
        assert!(html.contains("<h1>Not found</h1>") && html.contains(r#"aria-label="Sections""#), "{html}");
        assert!(html.contains(r#"<a href="/">Back to the draft</a>"#), "{html}");
    }

    /// The page at `to`, as text.
    async fn page(to: &url::Home) -> String {
        client().get(to).await.text().to_string()
    }

    /// The orders at `page`, sorted by `sort`.
    async fn orders(page: Option<usize>, sort: Option<OrderSort>) -> String {
        client().get(&url::Orders { page, sort, payout: None }).await.text().to_string()
    }

    /// The sale form, filled in with one copy at an ounce in Lightly Played: the rest as given.
    fn listing<'c>(app: &'c Client, price: &str, ships: &[Region], pricing: Pricing, floor: &str) -> Call<'c, FormBody> {
        let f = SellForm::FIELDS;
        let call = app
            .post(&HOME)
            .field(f.qty, 1)
            .field(f.price, price)
            .field(f.weight, 1.0)
            .field(f.condition, Condition::LightlyPlayed);
        ships.iter().fold(call, |call, region| call.field(f.ships, region)).field(f.pricing, pricing).field(f.floor, floor)
    }

    /// The status and the body.
    fn read(res: &Answer) -> (StatusCode, &str) {
        (res.status(), res.text())
    }

    /// The scripts are checked against these declarations by `npm run check`.
    #[test]
    fn script_types_match_the_server() {
        corten::types::Types::new()
            .components(&[crate::ui::tests::SortedTotals])
            .components(COMPONENTS)
            .components(corten_ui::COMPONENTS)
            .sync(concat!(env!("CARGO_MANIFEST_DIR"), "/types/app.d.ts"));
    }

    #[tokio::test]
    async fn the_page_preloads_the_scripts_it_uses_and_selects_the_tab_in_the_url() {
        let page = page(&url::Home { tab: Some(MarketTab::Offers), ..HOME }).await;
        for name in ["ui.number_field", "ui.combo_box", "ui.tab_group", "ui.menu_button", "ui.toaster", "ui.dialog"] {
            assert!(page.contains(&format!("/scripts/{name}.js\">")), "{name} is preloaded: {page}");
        }
        assert!(
            page.contains(r#"id="book-tab-1" href="/?tab=offers" aria-controls="book-panel-1" aria-selected="true""#),
            "{page}"
        );
    }

    /// Without the script, a sort header's link is the page the server sorts, with `aria-sort` on
    /// its column and the other direction for the next click.
    #[tokio::test]
    async fn a_sort_header_links_to_the_page_the_server_sorts() {
        let page = page(&url::Home { sold: Some(SoldBy::PriceDown), ..HOME }).await;
        let at = |name: &str| page.find(name).unwrap_or_else(|| panic!("{name}: {page}"));
        assert!(at("Ada Lovelace") < at("Grace Hopper") && at("Grace Hopper") < at("Alan Turing"), "{page}");
        let price = at(r#"aria-sort="descending""#);
        let header = &page[price..price + page[price..].find("</th>").unwrap()];
        assert!(header.contains(r#"href="/?sold=price""#) && header.contains("Price"), "{header}");
        assert!(!page.contains("data-ascending") && !page.contains("data-descending") && !page.contains("data-first"), "{page}");
        assert!(page.contains(r#"href="/?sold=day""#) && page.contains(r#"href="/?sold=buyer""#), "{page}");
        assert!(page.contains(r#"data-ref="price_value" data-ref-value='1240'"#), "{page}");
        // A hover does not fetch the sorted page, which a click sorting in place does not use.
        assert!(page.contains("<thead data-no-prefetch "), "{page}");
        // With no order asked, the rows are in day order, and Sold says so and links to the other way.
        let first = self::page(&HOME).await;
        let at = first.find(r#"aria-sort="ascending""#).unwrap_or_else(|| panic!("{first}"));
        let header = &first[at..at + first[at..].find("</th>").unwrap()];
        assert!(header.contains(r#"href="/?sold=day_down""#) && header.contains("Sold"), "{header}");
        assert_eq!(first.matches("aria-sort=").count(), 1, "{first}");
    }

    #[tokio::test]
    async fn the_paragraph_listens_for_the_event_the_copy_button_dispatches() {
        // A library's event carries its prefix; the listener names the event by its type, so the
        // two cannot drift apart.
        let page = page(&HOME).await;
        assert!(page.contains(r#"data-on='ui-copied:sku.counted($e,@copied,@copies)'"#), "{page}");
    }

    #[tokio::test]
    async fn the_form_answers_with_a_patch_or_the_page() {
        let app = client();
        let f = SellForm::FIELDS;
        let listed = || {
            app.post(&HOME)
                .field(f.qty, 2)
                .field(f.price, "12.50")
                .field(f.weight, 0.5)
                .field(f.condition, Condition::LightlyPlayed)
                .field(f.ships, Region::Us)
                .field(f.ships, Region::Eu)
                .field(f.pricing, Pricing::Fixed)
                .field(f.floor, "")
        };
        let patch = listed().mode(Mode::Action).await;
        assert_eq!(
            patch.text(),
            r#"<span id="result">Listed 2 Lightly Played Ashen Drake at $12.50 each, 0.5 oz to ship.</span>"#
        );
        // Without JavaScript the page comes back at the draft's own address, which answers a GET.
        let page = listed().await;
        assert_eq!(page.status(), StatusCode::OK);
        assert!(page.text().contains("<html") && page.text().contains("Listed 2 Lightly Played Ashen Drake"));
    }

    /// A discount takes any decimals and stays off both its ends: the input hints at 0 and 100,
    /// and the handler refuses those ends with the message that says "above".
    #[tokio::test]
    async fn a_discount_is_above_0_and_below_100_with_any_decimals() {
        let app = client();
        let f = SellForm::FIELDS;
        let sent = |discount: &str| listing(&app, "1", &[Region::Us], Pricing::Fixed, "").field(f.discount, discount);
        let listed = sent("37.5").mode(Mode::Action).await;
        assert_eq!(
            read(&listed),
            (
                StatusCode::OK,
                r#"<span id="result">Listed 1 Lightly Played Ashen Drake at $1.00 each, 1.0 oz to ship, 37.5% off two or more.</span>"#
            )
        );
        for (discount, status) in [("0.001", StatusCode::OK), ("99.999", StatusCode::OK), ("", StatusCode::OK)] {
            assert_eq!(sent(discount).mode(Mode::Action).await.status(), status, "{discount}");
        }
        let refused = r#"<span id="result">Enter a discount above 0 and below 100 percent, or none.</span>"#;
        for discount in ["0", "100", "-1", "1e3", "half"] {
            let res = sent(discount).mode(Mode::Action).await;
            assert_eq!(read(&res), (StatusCode::UNPROCESSABLE_ENTITY, refused), "{discount}");
        }
        // Without JavaScript the form comes back with the discount as sent.
        let page = sent("100").await;
        assert!(page.text().contains(r#"name="discount" value="100" min="0" max="100" step="any""#), "{}", page.text());
    }

    /// What the browser stops when its script runs (no region, offers with no lowest one), the
    /// handler refuses without it.
    #[tokio::test]
    async fn a_listing_that_ships_nowhere_or_takes_offers_without_a_floor_is_refused() {
        let app = client();
        for (sent, message) in [
            (listing(&app, "1", &[], Pricing::Fixed, ""), "Choose where you ship."),
            (listing(&app, "1", &[Region::Ca], Pricing::Offers, ""), "Enter the lowest offer you accept."),
            (listing(&app, "1.2.3", &[Region::Ca], Pricing::Fixed, ""), "Enter a price, such as 12.50."),
        ] {
            let res = sent.mode(Mode::Action).await;
            assert_eq!(read(&res), (StatusCode::UNPROCESSABLE_ENTITY, &*format!(r#"<span id="result">{message}</span>"#)));
        }
        let res = listing(&app, "$1,299.50", &[Region::Ca], Pricing::Offers, "5").mode(Mode::Action).await;
        assert_eq!(res.status(), StatusCode::OK);
    }

    /// The choices are enums: a word the page does not offer (a forged post) is refused before the
    /// handler runs, as a malformed number is.
    #[tokio::test]
    async fn a_word_the_page_does_not_offer_is_refused() {
        let app = client();
        let f = SellForm::FIELDS;
        /// The fields every one of these sends as the page offers them.
        fn rest(call: Call<'_, FormBody>) -> Call<'_, FormBody> {
            let f = SellForm::FIELDS;
            call.field(f.qty, 1).field(f.price, "1").field(f.weight, 1.0).field(f.floor, "")
        }
        for (word, forged) in [
            (
                "mint",
                rest(app.post(&HOME))
                    .field(f.condition.untyped(), "mint")
                    .field(f.ships, Region::Us)
                    .field(f.pricing, Pricing::Fixed),
            ),
            (
                "mars",
                rest(app.post(&HOME))
                    .field(f.condition, Condition::LightlyPlayed)
                    .field(f.ships.untyped(), "mars")
                    .field(f.pricing, Pricing::Fixed),
            ),
            (
                "auction",
                rest(app.post(&HOME))
                    .field(f.condition, Condition::LightlyPlayed)
                    .field(f.ships, Region::Us)
                    .field(f.pricing.untyped(), "auction"),
            ),
        ] {
            assert_eq!(forged.await.status(), StatusCode::UNPROCESSABLE_ENTITY, "{word}");
        }
        // An address with a tab the page does not have (an old link, a renamed tab) reads as no tab:
        // the page opens on its first, where a posted word it does not offer is refused above.
        let tab = app.get(&Local::parse("/?tab=bids").unwrap()).await;
        assert_eq!(tab.status(), StatusCode::OK, "a tab the page does not have");
    }

    #[tokio::test]
    async fn the_address_opens_the_sale_sheet_and_its_link_closes_it() {
        let open = page(&url::Home { sale: Some(Sale::Last), ..HOME }).await;
        assert!(
            open.contains(r#"<dialog data-scope="sale-sheet" class="sheet__sheet sheet__right sheet__md" open aria-label="Last sale" data-on='connect:ui.dialog.modalClosedBy($t,@close,$s)'>"#),
            "{open}"
        );
        assert!(
            open.contains(r#"<a class="button__button button__ghost button__sm" data-ref="close" href="/">Close</a>"#),
            "{open}"
        );
        let home = page(&HOME).await;
        assert!(!home.contains("Last sale\""), "drawn only when the address names it: {home}");
        assert!(
            home.contains(r#"<a class="button__button button__link button__sm" href="/?sale=last" interestfor="last-sale-tip" aria-describedby="last-sale-tip">Last sale</a>"#),
            "{home}"
        );
    }

    #[tokio::test]
    async fn a_refused_rename_draws_the_dialog_open() {
        let app = client();
        let rename = |name| app.post(&HOME.rename()).field(RenameForm::FIELDS.name, name);
        let patch = rename(" ").mode(Mode::Action).await;
        let patch = patch.text();
        assert!(
            patch.starts_with(r#"<dialog data-scope="rename-dialog" class="dialog__dialog dialog__md" id="rename" open aria-label="Rename the draft" data-on='connect:ui.dialog.modal($t,{signal:$s}) corten:error:ui.dialog.failed($e,$t,@said)'>"#),
            "{patch}"
        );
        assert!(patch.contains("aria-invalid=\"true\"") && patch.contains("Give the draft a name."), "{patch}");
        let page = rename("").await;
        let page = page.text();
        assert!(
            page.contains("<html")
                && page.contains(r#"<dialog data-scope="rename-dialog" class="dialog__dialog dialog__md" id="rename" open"#),
            "{page}"
        );
        let home = self::page(&HOME).await;
        assert!(
            home.contains(r#"<dialog data-scope="rename-dialog" class="dialog__dialog dialog__md" id="rename" aria-label"#),
            "drawn closed: {home}"
        );
        // Refused at another view of the draft, the page is that view, and its dialog sends the
        // corrected name from there.
        let offers = url::Home { tab: Some(MarketTab::Offers), period: Some(Period::Week), ..HOME };
        let page = app.post(&offers.rename()).field(RenameForm::FIELDS.name, " ").await;
        let page = page.text();
        assert!(
            page.contains(r#"href="/?tab=offers&amp;period=week" aria-controls="book-panel-1" aria-selected="true""#)
                && page.contains(r#"action="/?tab=offers&amp;period=week&amp;do=rename""#),
            "{page}"
        );
        let renamed = app.post(&offers.rename()).field(RenameForm::FIELDS.name, "Spring draft").await;
        assert_eq!(renamed.headers()["location"], "/?tab=offers&period=week");
        assert!(!patch.contains("alert__destructive alert__soft\" role="), "a field's error alone draws no form alert: {patch}");
        // The other draft's name: the form says why, in the kit's destructive alert, and the field
        // is marked.
        let taken = rename(" holiday LOT ").mode(Mode::Action).await;
        assert_eq!(taken.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let taken = taken.text();
        assert!(
            taken.contains(r#"<div class="alert__alert alert__destructive alert__soft" role="alert"><p>Your other draft is named Holiday lot. Rename that one first, or choose another name.</p></div>"#)
                && taken.contains("Choose another name.")
                && taken.contains("aria-invalid=\"true\""),
            "{taken}"
        );
    }

    /// Each page's links are typed routes: the first page's address has no number, and a number
    /// past the last reads as the last.
    #[tokio::test]
    async fn the_orders_link_to_their_pages() {
        let first = orders(None, None).await;
        assert!(first.contains(r#"<a class="#) && first.contains(r#"href="/orders?page=2" rel="next""#), "{first}");
        assert!(first.contains(r#"href="/orders" aria-current="page">1</a>"#), "{first}");
        assert!(first.contains(">AL<") && !first.contains(">BL<"), "four to a page: {first}");
        let last = orders(Some(9), None).await;
        assert!(last.contains(r#"href="/orders?page=3" aria-current="page">3</a>"#), "{last}");
        assert!(last.contains(">JB<") && !last.contains(">AL<"), "{last}");
    }

    #[tokio::test]
    async fn the_orders_sort_by_their_total() {
        let unsorted = orders(None, None).await;
        assert!(unsorted.contains(r#"href="/orders?sort=total_up""#) && !unsorted.contains("aria-sort"), "{unsorted}");
        // The kit's Field writes the label's `for` and the hint's id from the control's id.
        assert!(
            unsorted.contains(r#"<label for="handling">"#)
                && unsorted.contains(r#"id="handling-hint">From 1 to 5.</p>"#)
                && unsorted.contains(r#"aria-describedby="handling-hint""#),
            "{unsorted}"
        );
        let up = orders(None, Some(OrderSort::TotalUp)).await;
        assert!(up.contains(r#"aria-sort="ascending""#) && up.contains(r#"href="/orders?sort=total_down""#), "{up}");
        assert!(up.contains(">JB<") && up.contains(">BL<") && !up.contains(">AL<"), "the four smallest: {up}");
        assert!(up.contains(r#"href="/orders?page=2&amp;sort=total_up" rel="next""#), "a page keeps the order: {up}");
        let down = orders(None, Some(OrderSort::TotalDown)).await;
        assert!(down.contains(r#"aria-sort="descending""#) && down.contains(r#"href="/orders?sort=total_up""#), "{down}");
        assert!(down.contains(">ED<") && !down.contains(">JB<"), "the four largest: {down}");
    }

    #[tokio::test]
    async fn saved_settings_go_back_to_the_orders_with_a_notice() {
        let app = client();
        let f = SettingsForm::FIELDS;
        let res = app
            .post(&url::Settings)
            .field(f.warehouse, Warehouse::Austin)
            .field(f.labels, LabelSize::Letter)
            .field(f.handling, 3)
            .field(f.note, "")
            .await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers()["location"], "/orders");
        let forged = app
            .post(&url::Settings)
            .field(f.warehouse.untyped(), "mars")
            .field(f.labels, LabelSize::Letter)
            .field(f.handling, 3)
            .await;
        assert_eq!(forged.status(), StatusCode::UNPROCESSABLE_ENTITY, "a warehouse the page does not offer");
    }

    #[test]
    fn a_field_shows_its_hint_and_its_error_together() {
        use crate::ui::field::Field;

        #[derive(Id)]
        struct CopiesFormId;
        #[derive(Fields)]
        struct Copies {
            #[expect(dead_code, reason = "the test reads only the field's name")]
            copies: u32,
        }
        let f = Copies::FIELDS;
        let mut errors = Errors::new();
        errors.add(f.copies, "Too many.");
        let e = errors.within(CopiesFormId);
        // The label, the control, its hint and its error, all named from the one field.
        let html = html! {
            <form>
                <Field id={e.id(f.copies)} label="Copies" hint="From 1 to 5." error={e.message(f.copies)}>
                    <input {..e.control(f.copies).hint()}>
                </Field>
            </form>
        }
        .to_html();
        assert!(html.contains(r#"<label for="copies-form-copies">Copies</label>"#), "{html}");
        assert!(
            html.contains(r#"<input id="copies-form-copies" name="copies" aria-invalid="true" aria-describedby="copies-form-copies-hint copies-form-copies-error">"#),
            "{html}"
        );
        assert!(html.contains(r#"id="copies-form-copies-hint">From 1 to 5.</p>"#), "{html}");
        assert!(html.contains(r#"id="copies-form-copies-error""#) && html.contains("Too many."), "{html}");
    }

    #[tokio::test]
    async fn saving_answers_with_a_toast() {
        let app = client();
        let patch = app.post(&HOME.save()).mode(Mode::Action).await;
        assert_eq!(patch.text(), r#"<div id="ui-toast">Draft saved.</div>"#);
        // Without JavaScript: back to the draft, whose toaster says it once.
        let saved = app.post(&HOME.save()).await;
        assert_eq!((saved.status(), saved.headers()["location"].to_str().unwrap()), (StatusCode::SEE_OTHER, "/"));
        // Saved from another view of the draft, back to that view: the post's address is the
        // view's, with `do=save`.
        let offers = url::Home { tab: Some(MarketTab::Offers), period: Some(Period::Week), ..HOME };
        assert_eq!(offers.save().to_string(), "/?tab=offers&period=week&do=save");
        let drawn = self::page(&offers).await;
        assert!(drawn.contains(r#"action="/?tab=offers&amp;period=week&amp;do=save""#), "{drawn}");
        let back = app.post(&offers.save()).await;
        assert_eq!(back.headers()["location"], "/?tab=offers&period=week");
        let renamed = app.post(&offers.rename()).field(RenameForm::FIELDS.name, "Spring lot").await;
        assert_eq!(renamed.headers()["location"], "/?tab=offers&period=week");
        let notice = saved.cookie("__Host-corten-notice").unwrap();
        let page = app.get(&HOME).cookie("__Host-corten-notice", notice).await;
        assert!(
            page.text().contains(r#"<div data-ref="status" role="status"><div id="ui-toast">Draft saved.</div></div>"#),
            "{}",
            page.text()
        );
        let home = self::page(&HOME).await;
        assert!(home.contains(r#"<div id="ui-toast" hidden></div>"#), "{home}");
    }

    /// A publish refused (409) answers with a failed toast, marked, as a patch and in the page
    /// without JavaScript.
    #[tokio::test]
    async fn a_failed_publish_answers_with_a_failed_toast() {
        let app = client();
        let sold = "Not published: the last copy of the card sold while you were editing.";
        let patch = app.post(&HOME.publish()).mode(Mode::Action).await;
        assert_eq!(patch.status(), StatusCode::CONFLICT);
        assert_eq!(patch.text(), format!(r#"<div id="ui-toast" data-failed>{sold}</div>"#));
        let page = app.post(&HOME.publish()).await;
        assert_eq!(page.status(), StatusCode::CONFLICT);
        let failed = format!(r#"<div data-ref="status" role="status"><div id="ui-toast" data-failed>{sold}</div></div>"#);
        assert!(page.text().contains(&failed), "{}", page.text());
    }
}
