//! Name conversions between Rust, HTML and JavaScript.

/// `OfferList` to `offer-list`.
pub fn kebab(name: &str) -> String {
    words(name).join("-")
}

/// Rust's keywords that are a word elsewhere: those a raw identifier may be (`r#type`), so not
/// `self`, `Self`, `super` and `crate`, and not `true` and `false`.
pub const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "type", "unsafe", "use",
    "where", "while", "yield", "macro", "box", "priv", "final", "override", "abstract", "become", "do", "typeof", "unsized",
    "virtual", "try", "gen",
];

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
