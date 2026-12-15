//! Reading one tag as the HTML standard's tokenizer reads it: the developer checks' token scan
//! ([`super::scan`]) and the page's choice of runtime ([`crate::script::Runtime`]) share it.

pub(crate) fn space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\x0c' | b'\r' | b' ')
}

pub(crate) fn delimiter(byte: u8) -> bool {
    space(byte) || matches!(byte, b'/' | b'>')
}

/// A start or end tag, from its name through its `>`. The caller can discard end-tag
/// attributes without allocating. Values are returned as written, not entity-decoded. An
/// unfinished tag returns one past EOF, even if its last byte is `>` inside a quote.
pub(crate) fn read_tag<'a>(html: &'a str, from: usize, mut attr: impl FnMut(&'a str, &'a str)) -> (&'a str, usize, bool) {
    let bytes = html.as_bytes();
    let name_end = from + bytes[from..].iter().position(|&b| delimiter(b)).unwrap_or(bytes.len() - from);
    let skip = |at| at + bytes[at..].iter().take_while(|&&b| space(b)).count();
    let mut i = skip(name_end);
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'>' => return (&html[from..name_end], i + 1, false),
            b'/' => {
                if bytes.get(i + 1) == Some(&b'>') {
                    return (&html[from..name_end], i + 2, true);
                }
                i = skip(i + 1);
            }
            _ => {
                let start = i;
                // An `=` as the first character belongs to the attribute name.
                i += 1;
                while bytes.get(i).is_some_and(|&b| !delimiter(b) && b != b'=') {
                    i += 1;
                }
                let name = &html[start..i];
                i = skip(i);
                let mut value = "";
                if bytes.get(i) == Some(&b'=') {
                    i = skip(i + 1);
                    if let Some(&quote @ (b'\'' | b'"')) = bytes.get(i) {
                        let start = i + 1;
                        let end = html[start..].find(quote as char).map_or(bytes.len(), |n| start + n);
                        value = &html[start..end];
                        i = (end + 1).min(bytes.len());
                    } else {
                        let start = i;
                        while bytes.get(i).is_some_and(|&b| !space(b) && b != b'>') {
                            i += 1;
                        }
                        value = &html[start..i];
                    }
                    i = skip(i);
                }
                attr(name, value);
            }
        }
    }
    (&html[from..name_end], i + 1, false)
}
