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
        description: "A stock watchlist: the stocks you follow with their prices live, the market's news, price alerts and your account.",
        live: links::watchlist_live,
        source: links::watchlist,
    },
    Example {
        name: "card-market",
        description: "A trading card store: popular cards, categories, and an item page with listings, offers and a price alert.",
        live: links::card_market_live,
        source: links::card_market,
    },
    Example {
        name: "seller-desk",
        description: "A seller's inventory screen: a grid of 500 cards with selection, shift-click ranges, select all, filter, sort, inline price edits, a confirm dialog before archiving, live stock levels, and a statement of what the stock is worth.",
        live: links::seller_desk_live,
        source: links::seller_desk,
    },
    Example {
        name: "deck-builder",
        description: "A deck builder: a player's collection of 240 cards on one side, the deck they build from it on the other.",
        live: links::deck_builder_live,
        source: links::deck_builder,
    },
    Example {
        name: "ui-gallery",
        description: "A seller's draft listing for one card, built from every corten-ui component.",
        live: links::ui_gallery_live,
        source: links::ui_gallery,
    },
    Example {
        name: "auction-room",
        description: "A live card auction. People sign in and bid on the same lots at once; everyone watching a lot sees its price, its latest bids and the time left change as they happen, and a bidder who is outbid is told on every page they have open, and no one else is.",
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
                "Six live apps show Corten from a stock watchlist to a real-time auction. Open one or read its source."
            </p>
            <div class={Grid}>
                for example in EXAMPLES {
                    <article class={Card}>
                        <h3 class={Name}><a href={(example.live)()}>{example.name}</a></h3>
                        <p>{example.description}</p>
                        <a class={Source} href={(example.source)()}>"Source"</a>
                    </article>
                }
            </div>
        </section>
    }
}
