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
        description: "It is the client-heavy example: everything the grid does in the browser is a function its markup calls, with no client framework.",
        live: links::seller_desk_live,
        source: links::seller_desk,
    },
    Example {
        name: "deck-builder",
        description: "It is the example of a rich client screen: everything a change does on the page happens in the browser with no round trip, and the deck rules stay on the server.",
        live: links::deck_builder_live,
        source: links::deck_builder,
    },
    Example {
        name: "ui-gallery",
        description: "Every part is drawn by the UI kit (`corten ui`), from the kit's own files, so the page is what an app that ran `corten ui add --all` gets.",
        live: links::ui_gallery_live,
        source: links::ui_gallery,
    },
    Example {
        name: "auction-room",
        description: "A live card auction.",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn descriptions_are_in_their_readmes() {
        let readmes = [
            include_str!("../../../examples/watchlist/README.md"),
            include_str!("../../../examples/card-market/README.md"),
            include_str!("../../../examples/seller-desk/README.md"),
            include_str!("../../../examples/deck-builder/README.md"),
            include_str!("../../../examples/ui-gallery/README.md"),
            include_str!("../../../examples/auction-room/README.md"),
        ];
        for (example, readme) in EXAMPLES.iter().zip(readmes) {
            assert!(flat(readme).contains(&flat(example.description)), "{} description is not in its README", example.name);
        }
    }
}
