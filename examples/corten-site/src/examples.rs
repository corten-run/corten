//! The six live example apps, with their own short descriptions and source links.
use corten::http::Uri;
use corten::prelude::*;

use crate::links;

struct Example {
    name: &'static str,
    description: &'static str,
    live: fn() -> Uri,
    source: fn() -> Uri,
}

const EXAMPLES: [Example; 6] = [
    Example {
        name: "watchlist",
        description: "A stock watchlist with live prices, market news, alerts and an account.",
        live: links::watchlist_live,
        source: links::watchlist,
    },
    Example {
        name: "card-market",
        description: "A trading card store with popular cards, categories, listings, offers and price alerts.",
        live: links::card_market_live,
        source: links::card_market,
    },
    Example {
        name: "seller-desk",
        description: "A seller's inventory screen with selection, filtering, sorting, inline price edits, live stock and its value.",
        live: links::seller_desk_live,
        source: links::seller_desk,
    },
    Example {
        name: "deck-builder",
        description: "A deck builder with a collection on one side and the deck on the other.",
        live: links::deck_builder_live,
        source: links::deck_builder,
    },
    Example {
        name: "ui-gallery",
        description: "A seller's draft listing built from every corten-ui component.",
        live: links::ui_gallery_live,
        source: links::ui_gallery,
    },
    Example {
        name: "auction-room",
        description: "A live card auction where signed-in bidders see shared prices, bids, time left and outbid notices.",
        live: links::auction_room_live,
        source: links::auction_room,
    },
];

#[component(css)]
pub fn Examples() -> impl Render {
    html! {
        <section class={Examples}>
            <h2 class={Heading}>"Examples"</h2>
            <p class={Intro}>
                "Six live apps show Corten in practice. Open one or read its source."
            </p>
            <div class={Grid}>
                for example in EXAMPLES {
                    <article class={Card}>
                        <h3 class={Name}><a href={(example.live)()}>{example.name}</a></h3>
                        <p>{example.description}</p>
                        <a class={Source} href={(example.source)()}>{example.name} " source"</a>
                    </article>
                }
            </div>
        </section>
    }
}
