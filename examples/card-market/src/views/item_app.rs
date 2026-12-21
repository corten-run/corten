//! The item as a view an agent's host shows for the `items.get` tool (an MCP App,
//! `agent::Ui::view` in app.rs). The host reads the document once, before any call and without its
//! arguments, so the server draws no item: the script fills the view from the tool's result
//! (`corten/host`), and the listings are rows of a `#[component(view)]` it makes from a template.
//! A price alert is set by calling the `alerts.create` tool through the host.
use corten::{Component, prelude::*};

use crate::{routes, text::Msg, theme};

/// What the view's document holds: the tokens, then the view's own components.
pub const ITEM_APP: &[Component] = &[theme::TOKENS, ItemApp, ListingLine];

/// One listing: the script writes it from the tool's result.
#[component(view, css = ItemApp)]
pub fn ListingLine<'a>(id: &'a str, seller: &'a str, condition: &'a str, price: &'a str) -> impl Render {
    html! {
        <tr key={id}>
            <td>{seller}</td>
            <td>{condition}</td>
            <td class={Amount}>{price}</td>
        </tr>
    }
}

/// The view: the item's title and listings once the tool's result arrives, and a price alert.
#[component(css, js)]
pub fn ItemApp(t: Msg) -> impl Render {
    let (title, body, row, email, below, message) = refs();
    // The server has no rows to draw: the host reads the document before the tool runs.
    let none: [&str; 0] = [];
    html! {
        <section class={Card} on:connect={js::show(title, body, row, message, signal)}>
            <h1 ref={title}>{t.item_listings()}</h1>
            <table>
                <thead>
                    <tr>
                        <th>{t.table_seller()}</th>
                        <th>{t.table_condition()}</th>
                        <th>{t.table_price()}</th>
                    </tr>
                </thead>
                <tbody ref={body}>for id in none { <ListingLine id={id} seller="" condition="" price="" /> }</tbody>
                <template ref={row}><ListingLine id="" seller="" condition="" price="" /></template>
            </table>
            <h2>{t.alert_title()}</h2>
            <p class={Alert}>
                <label>{t.alert_email()}<input type="email" ref={email}></label>
                <label>{t.alert_below()}<input type="text" inputmode="decimal" ref={below}></label>
                <button type="button" on:click={js::alert(email, below, message)}>{t.alert_submit()}</button>
            </p>
            <p class={Message} role="status" ref={message}></p>
            <p><a href={routes::Home}>{t.error_home()}</a></p>
        </section>
    }
}

/// The view's whole document, as `Ui::view` takes it.
pub fn item_app_document(t: Msg) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <meta name="color-scheme" content="light dark">
                <title>{t.item_listings()}</title>
                <Corten />
            </head>
            <body>
                <main><ItemApp t={t} /></main>
            </body>
        </html>
    }
}
