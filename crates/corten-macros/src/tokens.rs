//! Small helpers for building output tokens with `proc_macro` alone.

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// A compile error at a span.
pub type Error = (Span, String);

pub fn err<T>(span: Span, message: impl Into<String>) -> Result<T, Error> {
    Err((span, message.into()))
}

/// The output buffer's name. Mixed-site hygiene keeps it out of reach of the user's expressions.
pub fn out_ident() -> Ident {
    Ident::new("__corten_out", Span::mixed_site())
}

/// Parses `template` and replaces the identifier `__OUT` with [`out_ident`] and `__A0`, `__A1`, ...
/// with `args`. The arguments keep their own spans, so errors in user code point at user code.
pub fn q(template: &str, args: &[TokenStream]) -> TokenStream {
    subst(template.parse().expect("generated code parses"), args)
}

/// [`q`] with the template's own tokens located at `at`, so an error in them points there.
pub fn q_at(at: Span, template: &str, args: &[TokenStream]) -> TokenStream {
    subst(crate::html::respan(template.parse().expect("generated code parses"), at), args)
}

fn subst(tokens: TokenStream, args: &[TokenStream]) -> TokenStream {
    let mut out = TokenStream::new();
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                if name == "__OUT" {
                    out.extend([TokenTree::Ident(out_ident())]);
                } else if let Some(n) = name.strip_prefix("__A").and_then(|n| n.parse::<usize>().ok()) {
                    out.extend(args[n].clone());
                } else {
                    out.extend([TokenTree::Ident(ident)]);
                }
            }
            TokenTree::Group(group) => {
                let mut copy = Group::new(group.delimiter(), subst(group.stream(), args));
                // Parentheses around an argument alone (`&(__A0)`) take its first token's span. The
                // compiler gives an expression in parentheses their span when it lies inside them, so
                // the template's (the whole macro call) would be where an error in the argument
                // points: `row(2)` with `row` a local would be "this call" across the whole `html!`.
                let span = match group.stream().into_iter().collect::<Vec<_>>().as_slice() {
                    [TokenTree::Ident(only)] => only
                        .to_string()
                        .strip_prefix("__A")
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|n| args[n].clone().into_iter().next())
                        .map_or(group.span(), |first| first.span()),
                    _ => group.span(),
                };
                copy.set_span(span);
                out.extend([TokenTree::Group(copy)]);
            }
            other => out.extend([other]),
        }
    }
    out
}

/// `::core::compile_error! { "message" }` at `span`.
pub fn compile_error(span: Span, message: &str) -> TokenStream {
    let mut tokens: Vec<TokenTree> = vec![
        Punct::new(':', Spacing::Joint).into(),
        Punct::new(':', Spacing::Alone).into(),
        Ident::new("core", span).into(),
        Punct::new(':', Spacing::Joint).into(),
        Punct::new(':', Spacing::Alone).into(),
        Ident::new("compile_error", span).into(),
        Punct::new('!', Spacing::Alone).into(),
        Group::new(Delimiter::Brace, TokenTree::from(Literal::string(message)).into()).into(),
    ];
    for token in &mut tokens {
        token.set_span(span);
    }
    tokens.into_iter().collect()
}

pub fn literal(text: &str) -> TokenStream {
    TokenTree::from(Literal::string(text)).into()
}

pub fn stream(tokens: impl IntoIterator<Item = TokenTree>) -> TokenStream {
    tokens.into_iter().collect()
}

/// Wraps tokens in parentheses, so an expression spliced into generated code stays one expression.
/// `tokens` in parentheses, which take the first token's span: the compiler gives an expression
/// in parentheses their span when it lies inside them, so the call site's (the whole macro call)
/// would be where an error in the expression points (see `subst`).
pub fn parens(tokens: TokenStream) -> TokenStream {
    let first = tokens.clone().into_iter().next().map(|t| t.span());
    let mut group = Group::new(Delimiter::Parenthesis, tokens);
    if let Some(span) = first {
        group.set_span(span);
    }
    TokenTree::Group(group).into()
}

pub fn is_punct(token: Option<&TokenTree>, ch: char) -> bool {
    matches!(token, Some(TokenTree::Punct(p)) if p.as_char() == ch)
}

pub fn is_ident(token: Option<&TokenTree>, name: &str) -> bool {
    matches!(token, Some(TokenTree::Ident(i)) if i.to_string() == name)
}

/// Collect the explicit bindings of a use tree. A group inherits its path
/// prefix for `self`, even through another pair of braces. Globs name no item.
pub fn use_tree(tree: &[TokenTree], prefix: Option<&Ident>, names: &mut Vec<Ident>) {
    let mut last = None;
    for (i, token) in tree.iter().enumerate() {
        match token {
            TokenTree::Ident(id) if id.to_string() == "as" => {
                if let Some(TokenTree::Ident(alias)) = tree.get(i + 1) {
                    if alias.to_string() != "_" {
                        names.push(alias.clone());
                    }
                }
                return;
            }
            TokenTree::Ident(id) => last = Some(id),
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                let inner: Vec<_> = g.stream().into_iter().collect();
                for part in inner.split(|t| is_punct(Some(t), ',')) {
                    use_tree(part, last.or(prefix), names);
                }
                return;
            }
            TokenTree::Punct(p) if p.as_char() == '*' => return,
            _ => {}
        }
    }
    if let Some(id) = last {
        match id.to_string().as_str() {
            "self" => names.extend(prefix.cloned()),
            "super" | "crate" => {}
            _ => names.push(id.clone()),
        }
    }
}

/// The value of a string literal (plain or raw), or `None` for any other literal.
pub fn string_value(literal: &Literal) -> Option<String> {
    let text = literal.to_string();
    if let Some(rest) = text.strip_prefix('r') {
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        let body = rest[hashes..].strip_prefix('"')?;
        return Some(body[..body.len() - 1 - hashes].to_string());
    }
    let body = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                out.push(u8::from_str_radix(&hex, 16).ok()? as char);
            }
            'u' => {
                chars.next()?;
                let hex: String = chars.by_ref().take_while(|c| *c != '}').filter(|c| *c != '_').collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            '\n' | '\r' => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The text a non-string literal prints as in HTML: a number as written (without `_`), a char
/// as itself. `None` for byte strings and numbers with a type suffix.
pub fn literal_text(literal: &Literal) -> Option<String> {
    let text = literal.to_string();
    if let Some(c) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        return format!("\"{c}\"").parse::<Literal>().ok().and_then(|l| string_value(&l));
    }
    let number = text.starts_with(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '_' | 'e' | 'E' | '-' | '+'));
    number.then(|| text.replace('_', ""))
}

/// Escapes text for HTML text and double-quoted attributes, the same way the runtime does.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
