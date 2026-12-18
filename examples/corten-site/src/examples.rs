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
        description: "A seller's inventory screen: a grid of 500 cards with selection, shift-click ranges, select all, filter, sort, inline price edits.",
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
        description: "A live card auction. People sign in and bid on the same lots at once; everyone watching a lot sees its price, its latest bids and the time left change as they happen.",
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

    /// Markdown as it reads: `[text](target)` becomes its text and backticks go.
    fn plain(markdown: &str) -> String {
        let mut out = String::new();
        let mut rest = markdown;
        while let Some(open) = rest.find('[') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            match after.find("](").and_then(|close| after[close + 2..].find(')').map(|end| (close, close + 2 + end))) {
                Some((close, end)) => {
                    out.push_str(&after[..close]);
                    rest = &after[end + 1..];
                }
                None => {
                    out.push('[');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out.replace('`', "")
    }

    #[test]
    fn a_link_reads_as_its_text() {
        assert_eq!(
            plain("built from every [`corten-ui`](../../crates/corten-ui) component"),
            "built from every corten-ui component"
        );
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
            // The README as read: a link is its text and code is its words. A description may end
            // its fragment of the README with a full stop.
            let said = flat(example.description.trim_end_matches('.'));
            assert!(flat(&plain(readme)).contains(&said), "{} description is not in its README", example.name);
        }
    }
}
