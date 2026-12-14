//! Name conversions between Rust, HTML and JavaScript.

/// `OfferList` to `offer-list`.
pub fn kebab(name: &str) -> String {
    words(name).join("-")
}

pub use crate::handler_types::snake;
use crate::handler_types::words;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_convert_between_rust_and_html_and_javascript() {
        assert_eq!(kebab("OfferList"), "offer-list");
        assert_eq!(snake("OfferList"), "offer_list");
        assert_eq!(kebab("Counter"), "counter");
        assert_eq!(snake("URLField"), "url_field");
        assert_eq!(kebab("Grid2Rows"), "grid2-rows");
    }
}
