//! Handler modules: the script next to a `#[component(js)]`, or a shared one from `script!`.
//!
//! The script is read when the crate compiles. Each `export function name(a, b)` becomes a Rust
//! function `name(a, b)` that returns the call the markup puts on an element, and each parameter's
//! JSDoc type (`@param {HTMLButtonElement} button`) becomes the bound on its argument, so
//! `js::enable(rows)` with `rows` on a `<tbody>` does not compile.
//!
//! A `@typedef` of elements (a group, `@typedef {object} Selection` with `@property` lines)
//! becomes a Rust struct `js::Selection { .. }` the markup builds and passes as one argument, and
//! a class imported from `"corten/events"` is the Rust `#[event]` type of the same name.

use std::{collections::BTreeSet, path::Path};

use proc_macro::{Delimiter, Group, Ident, Span, TokenStream, TokenTree};

use crate::{
    dom,
    tokens::{err, is_ident, is_punct, literal, q, Error},
};

/// One exported function.
#[derive(Debug)]
pub struct Handler {
    pub name: String,
    /// Each parameter: its name and its Rust bound.
    pub params: Vec<(String, Param)>,
    /// The JSDoc's description, for the Rust function's docs.
    pub doc: String,
}

#[derive(Debug, PartialEq)]
pub enum Param {
    /// A type Corten checks: a path under `::corten::script` (`el::HTMLButtonElement`).
    Checked(String),
    /// A group, a `@typedef` of the same script: the struct `js::Name`.
    Group(String),
    /// A typed event imported from `corten/events`: the Rust `#[event]` type in the component's
    /// module.
    Event(String),
    /// `FeedUrl<Level>`: the URL of a feed of the Rust type `Level` in the component's module.
    Feed(String),
    /// `ScreenUrl<SetListing>`: the URL of a screen whose data is the Rust type `SetListing` in the
    /// component's module.
    Screen(String),
    /// A type `corten::types` generated, `import("../types/app").SortBy`: a value of the Rust type
    /// `SortBy` in the component's module.
    Generated { name: String, import: String },
    /// A type Corten would check but cannot read (`FeedUrl<Level[]>`): why, for the error.
    Unreadable(String),
    /// A handler parameter whose type no call can be checked against (a set of names written as
    /// string literals, a generated declaration inside another type, any other JSON shape but
    /// `unknown`, an element, event or other browser value outside the checked forms): why. The
    /// handler compiles, so an export only other scripts call is the script's to type, and a call
    /// to it does not.
    Refused(String),
    /// Any other JSDoc type: a JSON value. A handler parameter is this only when it is `unknown`;
    /// any other becomes [`Param::Refused`].
    Any,
}

/// A `@typedef` whose properties include elements: one argument made of several.
#[derive(Debug)]
pub struct ArgGroup {
    pub name: String,
    pub fields: Vec<(String, Param)>,
    pub doc: String,
}

/// A script file and its handlers.
pub struct Module {
    /// Its name in the page: the file's stem, after the crate's prefix (`ui.combo_box`).
    pub name: String,
    pub file: String,
    pub path: String,
    /// What the browser receives: the source without its comments, each line where it was
    /// ([`crate::comments`]).
    pub served: String,
    pub handlers: Vec<Handler>,
    pub groups: Vec<ArgGroup>,
    /// It imports `keep` from `corten`: its handlers keep their component's state, so the
    /// component is scoped.
    pub keeps: bool,
    /// The names it imports from `corten` ([`from_corten`]).
    pub from_corten: Vec<String>,
    /// The classes it imports from `corten/events` when it runs (not a JSDoc type's), each the
    /// Rust `#[event]` in scope where the script is read: served with the script.
    pub imports: Vec<String>,
    /// The script modules it imports from its own directory (`import { load } from "./stripe.js"`
    /// is `stripe`), which a page that loads it preloads with it.
    pub siblings: Vec<String>,
}

impl Module {
    pub fn read(path: &Path, span: Span) -> Result<Module, Error> {
        let source = std::fs::read_to_string(path).map_err(|e| (span, format!("cannot read {}: {e}", path.display())))?;
        let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = file.strip_suffix(".js").unwrap_or(&file).to_string();
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !plain(&stem) {
            return err(
                span,
                format!("{file}: a script's name is letters, digits, _ and -, since the page names its module by it"),
            );
        }
        let prefix = prefix();
        let name = match prefix.clone() {
            Some(prefix) if !plain(&prefix) => {
                return err(
                    span,
                    format!("[package.metadata.corten] scripts = \"{prefix}\": a prefix is letters, digits, _ and -"),
                )
            }
            Some(prefix) => format!("{prefix}.{stem}"),
            None => stem,
        };
        let at = |(line, message): (usize, String)| (span, format!("{file}:{line}: {message}"));
        let (handlers, groups, imports, siblings) = parse_all(&source).map_err(at)?;
        // A library's scripts are served by their prefixed names, so a sibling is imported by its.
        if let Some(prefix) = &prefix {
            if let Some(other) = unprefixed(prefix, &siblings) {
                return err(
                    span,
                    format!("{file}: imports ./{other}.js, but this crate's scripts are served as {prefix}.{{name}}.js: write ./{prefix}.{other}.js"),
                );
            }
        }
        let from_corten = from_corten(&source).map_err(at)?;
        let keeps = from_corten.iter().any(|name| name == "keep");
        let served = crate::comments::strip(&source);
        Ok(Module {
            name,
            file,
            path: path.display().to_string(),
            served,
            handlers,
            groups,
            keeps,
            from_corten,
            imports,
            siblings,
        })
    }

    /// `::corten::script::Script { .. }`. `at` is the prefix for types named in the script:
    /// `""` in the component's module, `"super::"` in a `script!` module.
    pub fn literal(&self, at: &str) -> TokenStream {
        let mut names = TokenStream::new();
        for h in &self.handlers {
            names.extend(literal(&h.name));
            names.extend(q(",", &[]));
        }
        let mut events = TokenStream::new();
        // Each import is an `#[event]`, not another component's constant.
        // The file is still read where it is, so editing it rebuilds the crate.
        let mut checks = q("const _: &str = ::core::include_str!(__A0);", &[literal(&self.path)]);
        for class in &self.imports {
            events.extend(format!("{at}{class},").parse::<TokenStream>().expect("a path parses"));
            checks.extend(
                format!("const _: fn() = ::corten::script::__private::is_event::<{at}{class}>;")
                    .parse::<TokenStream>()
                    .expect("a path parses"),
            );
        }
        let mut siblings = TokenStream::new();
        for name in &self.siblings {
            siblings.extend(literal(name));
            siblings.extend(q(",", &[]));
        }
        let mut from_corten = TokenStream::new();
        for name in &self.from_corten {
            from_corten.extend(literal(name));
            from_corten.extend(q(",", &[]));
        }
        let mut types = TokenStream::new();
        for (name, import) in self.argument_types() {
            let ty = format!("{at}{name}").parse().expect("a type path parses");
            let path = Path::new(import);
            // Bare specifiers can be mapped by the app's TypeScript configuration.
            let path = (import.starts_with("./") || import.starts_with("../") || path.is_absolute()).then(|| {
                let path = Path::new(&self.path).parent().expect("a script has a directory").join(path);
                if import.ends_with(".js") {
                    path.with_extension("d.ts")
                } else {
                    path
                }
            });
            let declaration = match path.as_deref().and_then(Path::to_str) {
                Some(path) => q("::core::option::Option::Some(__A0)", &[literal(path)]),
                None => q("::core::option::Option::None", &[]),
            };
            types.extend(q("(__A0, __A1, ::corten::script::__private::ts::<__A2>()),", &[literal(name), declaration, ty]));
        }
        q(
            "{ __A5 ::corten::__script_literal!({ name: __A0, file: __A1, source: __A2, handlers: &[__A3], events: &[__A4], imports: &[__A6], from_corten: &[__A8], }, &[__A7]) }",
            &[literal(&self.name), literal(&self.file), literal(&self.served), names, events, checks, siblings, types, from_corten],
        )
    }

    /// The named JSON values in the checked handler signatures, including fields of a group
    /// that a handler takes. Feed and screen URLs pass links, not the JSON they point to.
    fn argument_types(&self) -> BTreeSet<(&str, &str)> {
        fn generated(param: &Param) -> Option<(&str, &str)> {
            match param {
                Param::Generated { name, import } => Some((name, import)),
                _ => None,
            }
        }
        let mut types = BTreeSet::new();
        for (_, param) in self.handlers.iter().flat_map(|handler| &handler.params) {
            if let Param::Group(name) = param {
                if let Some(group) = self.groups.iter().find(|group| group.name == *name) {
                    types.extend(group.fields.iter().filter_map(|(_, field)| generated(field)));
                }
            } else {
                types.extend(generated(param));
            }
        }
        types
    }

    /// `mod name { pub fn handler(..) -> Call<..> }`. `owner` is the shared module's component,
    /// marked rendered when a handler renders (a component's own script is its component's).
    /// `home` is the scoped component the handlers belong to, when it is known here (a scoped
    /// component's own script); otherwise a call falls back to the one rendering when it is made.
    pub fn module(
        &self,
        vis: TokenStream,
        ident: Ident,
        owner: TokenStream,
        home: Option<&str>,
        shared_items: Option<TokenStream>,
    ) -> TokenStream {
        let site = match (&shared_items, home) {
            (Some(_), _) => Some("Shared"),
            (None, Some(_)) => None,
            (None, None) => Some("Rootless"),
        };
        let declared_home = q(if home.is_some() { "true" } else { "false" }, &[]);
        let home = match home {
            Some(scope) => q("::core::option::Option::Some(__A0)", &[literal(scope)]),
            None => q("::corten::script::__private::current_scope()", &[]),
        };
        let mut fns = shared_items.unwrap_or_default();
        for g in &self.groups {
            fns.extend(group(g, &self.file, site));
        }
        for h in &self.handlers {
            let mut generics = TokenStream::new();
            let mut params = TokenStream::new();
            // The arguments as a tuple, `(a, b, c)`, or for more than a tuple takes, `Both` of two
            // halves, so a call takes any number, nested only as deep as the logarithm of the count.
            let (mut each_arg, mut each_out) = (Vec::new(), Vec::new());
            for (i, (name, param)) in h.params.iter().enumerate() {
                let ty: TokenStream = TokenTree::Ident(Ident::new(&format!("A{i}"), Span::call_site())).into();
                let arg: TokenStream = TokenTree::Ident(rust_ident(name, i)).into();
                let path = param_path(param);
                let bound = argument_bound(param, site);
                generics.extend(q("__A0: __A1", &[ty.clone(), bound]));
                // A refused type: a call does not compile, and says why (`#[deprecated]` below).
                if let Param::Refused(_) = param {
                    generics.extend(q("+ ::corten::script::Refused", &[]));
                }
                generics.extend(q(",", &[]));
                each_arg.push(q(
                    "::corten::script::__private::Typed::<__A0, __A1>::new(__A2)",
                    &[ty.clone(), path.clone(), arg.clone()],
                ));
                each_out.push(q("::corten::script::__private::Typed<__A0, __A1>", &[ty.clone(), path]));
                params.extend(q("__A0: __A1,", &[arg, ty]));
            }
            let args = tree(&each_arg, "::corten::script::__private::Both(__A0, __A1)");
            let outs = tree(&each_out, "::corten::script::__private::Both<__A0, __A1>");
            let doc = if h.doc.is_empty() { format!(" `{}` in {}.", h.name, self.file) } else { format!(" {}", h.doc) };
            let why: Vec<&str> = h
                .params
                .iter()
                .filter_map(|(_, p)| if let Param::Refused(why) = p { Some(why.as_str()) } else { None })
                .collect();
            if !why.is_empty() {
                let why = format!("{}: {}", self.file, why.join("; "));
                fns.extend(q("#[deprecated(note = __A0)]", &[literal(&why)]));
            }
            fns.extend(q(
                "#[doc = __A0] #[allow(non_snake_case, clippy::too_many_arguments)] #[must_use]
                pub fn __A1<__A2>(__A3) -> ::corten::script::__private::Call<__A4> {
                    ::corten::script::__private::Call::new(__A5, __A6, __A9, __A11, __A10, __A7, __A8)
                }",
                &[
                    literal(&doc),
                    TokenTree::Ident(rust_ident(&h.name, 0)).into(),
                    generics,
                    params,
                    outs,
                    literal(&self.name),
                    literal(&h.name),
                    owner.clone(),
                    args,
                    home.clone(),
                    q(if self.keeps { "true" } else { "false" }, &[]),
                    declared_home.clone(),
                ],
            ));
        }
        let mut out =
            q("#[doc = __A0] #[allow(dead_code, non_snake_case)]", &[literal(&format!(" The handlers in {}.", self.file))]);
        out.extend(vis);
        out.extend(q("mod __A0", &[TokenTree::Ident(ident).into()]));
        out.extend([TokenTree::Group(Group::new(Delimiter::Brace, fns))]);
        out
    }
}

/// The most arguments `Args` takes as one tuple: the longest tuple corten's `script.rs` gives
/// `Args` to (its `args!` list). The two change together.
const TUPLE: usize = 12;

/// `items` as one tuple when it takes them (`()` for none, `(a,)` for one), else `both` (`Both(..)`
/// for a value, `Both<..>` for its type) of its two halves, each made the same way.
fn tree(items: &[TokenStream], both: &str) -> TokenStream {
    if items.len() > TUPLE {
        let (left, right) = items.split_at(items.len() / 2);
        return q(both, &[tree(left, both), tree(right, both)]);
    }
    let mut inner = TokenStream::new();
    for item in items {
        inner.extend(item.clone());
        inner.extend(q(",", &[]));
    }
    TokenStream::from(TokenTree::Group(Group::new(Delimiter::Parenthesis, inner)))
}

/// The Rust type a parameter's argument is checked against.
fn argument_bound(param: &Param, site: Option<&str>) -> TokenStream {
    let mut bound = q("::corten::script::Arg<__A0>", &[param_path(param)]);
    // An HTMLElement fits these three JSDoc types. A rooted owner can
    // always supply it. Else check the argument at the resolved call site.
    if let Some(site) = site {
        if matches!(param, Param::Any | Param::Unreadable(_) | Param::Refused(_))
            || matches!(param, Param::Checked(p) if p == "el::HTMLElement" || p == "el::Element")
        {
            bound.extend(q(&format!("+ ::corten::script::__private::Accepted<::corten::script::__private::{site}>"), &[]));
        }
    }
    bound
}

fn param_path(param: &Param) -> TokenStream {
    match param {
        Param::Checked(path) => format!("::corten::script::{path}").parse().expect("a type path parses"),
        Param::Group(name) => TokenTree::Ident(Ident::new(&format!("__{name}Group"), Span::call_site())).into(),
        // The `#[event]` type, in the module of the component or `script!` that reads the script.
        Param::Event(class) => format!("super::{class}").parse().expect("a type path parses"),
        Param::Feed(rows) => format!("::corten::script::ts::FeedUrl<super::{rows}>").parse().expect("a type path parses"),
        Param::Screen(data) => format!("::corten::script::ts::ScreenUrl<super::{data}>").parse().expect("a type path parses"),
        Param::Generated { name, .. } => {
            format!("::corten::script::ts::Generated<super::{name}>").parse().expect("a type path parses")
        }
        Param::Unreadable(_) | Param::Refused(_) | Param::Any => q("::corten::script::ts::Any", &[]),
    }
}

/// A group: `pub struct Selection<A0: Arg<..>, ..> { pub rows: A0, .. }`, a marker type its
/// handlers' parameters name, and how it is written: `{rows:*row,all:@all}`.
fn group(g: &ArgGroup, file: &str, site: Option<&str>) -> TokenStream {
    let name: TokenStream = TokenTree::Ident(Ident::new(&g.name, Span::call_site())).into();
    let marker = param_path(&Param::Group(g.name.clone()));
    let mut bounded = TokenStream::new();
    let mut plain = TokenStream::new();
    let mut fields = TokenStream::new();
    let mut writes = TokenStream::new();
    for (i, (field, param)) in g.fields.iter().enumerate() {
        let ty: TokenStream = TokenTree::Ident(Ident::new(&format!("A{i}"), Span::call_site())).into();
        let path = param_path(param);
        let ident: TokenStream = TokenTree::Ident(rust_ident(field, i)).into();
        bounded.extend(q("__A0: __A1,", &[ty.clone(), argument_bound(param, site)]));
        plain.extend(q("__A0,", std::slice::from_ref(&ty)));
        fields.extend(q("pub __A0: __A1,", &[ident.clone(), ty.clone()]));
        writes.extend(q(
            "::corten::script::__private::group_field::<__A0, __A1>(__A2, __A3, &self.__A4, ctx, out);",
            &[ty, path, q(if i == 0 { "true" } else { "false" }, &[]), literal(field), ident],
        ));
    }
    let doc =
        if g.doc.is_empty() { format!(" `{}` in {file}: one argument made of several.", g.name) } else { format!(" {}", g.doc) };
    q(
        "#[doc = __A0] #[derive(Clone, Copy)] pub struct __A1<__A2> { __A3 }
        #[doc(hidden)] pub enum __A4 {}
        impl<__A2> ::corten::script::Arg<__A4> for __A1<__A5> {
            fn write_arg(&self, ctx: &::corten::script::__private::Ctx, out: &mut ::std::string::String) {
                out.push('{');
                __A6
                out.push('}');
            }
        }",
        &[literal(&doc), name, bounded, fields, marker, plain, writes],
    )
}

/// `[package.metadata.corten] scripts = "ui"` in the crate's Cargo.toml: a library's prefix for
/// the names it puts in the page, its scripts (`ui.combo_box`) and its components' roots
/// (`data-scope="ui-combo-box"`), so they never meet an app's.
pub fn prefix() -> Option<String> {
    let dir = std::env::var("CARGO_MANIFEST_DIR").ok()?;
    let manifest = std::fs::read_to_string(Path::new(&dir).join("Cargo.toml")).ok()?;
    let mut in_section = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_section = line == "[package.metadata.corten]";
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "scripts" {
                return Some(value.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

/// A JavaScript name as a Rust identifier: as is, raw for a Rust keyword, `a{i}` otherwise.
fn rust_ident(name: &str, i: usize) -> Ident {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn", "for", "if", "impl", "in",
        "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "type", "unsafe",
        "use", "where", "while", "yield", "macro", "box", "priv", "final", "override", "abstract", "become", "do", "typeof",
        "unsized", "virtual", "try", "gen",
    ];
    let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !plain {
        Ident::new(&format!("a{i}"), Span::call_site())
    } else if matches!(name, "self" | "Self" | "super" | "crate" | "_") {
        Ident::new(&format!("{name}_"), Span::call_site())
    } else if KEYWORDS.contains(&name) {
        Ident::new_raw(name, Span::call_site())
    } else {
        Ident::new(name, Span::call_site())
    }
}

/// True when the script imports `keep` from `corten` (`import { keep, subscribe } from "corten";`).
#[cfg(test)]
pub fn keeps(source: &str) -> Result<bool, (usize, String)> {
    from_corten(source).map(|names| names.iter().any(|name| name == "keep"))
}

/// The names the script imports from `corten` (`import { keep, subscribe } from "corten";` is
/// `keep` and `subscribe`), each once, in the order first imported: which build of the runtime a
/// page that loads it needs. Any other import of `corten` in code (a namespace or an
/// `import("corten")`) is an error, since it would hide them.
pub fn from_corten(source: &str) -> Result<Vec<String>, (usize, String)> {
    let by_name = "import corten's functions by name: import { keep } from \"corten\";";
    let lines: Vec<&str> = source.lines().collect();
    // Code without its comments: `//` to the end of the line and `/* .. */` (to the end of the line
    // when it closes on a later one), outside strings.
    let code = |line: &str| -> String {
        let mut out = String::new();
        let mut quote = None;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' || c == '`' => quote = Some(c),
                None if c == '/' && chars.peek() == Some(&'/') => break,
                None if c == '/' && chars.peek() == Some(&'*') => {
                    chars.next();
                    let mut prev = ' ';
                    let mut closed = false;
                    for c in chars.by_ref() {
                        if prev == '*' && c == '/' {
                            closed = true;
                            break;
                        }
                        prev = c;
                    }
                    if !closed {
                        break;
                    }
                    out.push(' ');
                    continue;
                }
                None => {}
            }
            out.push(c);
        }
        out.trim().to_string()
    };
    let mut imported: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        // A line inside a block comment (`* @param ..`).
        if trimmed.starts_with('*') {
            i += 1;
            continue;
        }
        let line = code(trimmed);
        let named = |text: &str| text.contains("\"corten\"") || text.contains("'corten'");
        if line.starts_with("import ") || line.starts_with("import{") {
            let start = i;
            let mut statement = line;
            // Until it ends with its module's name: `import {` and a name a line run on.
            while !statement.ends_with([';', '"', '\'']) && i + 1 < lines.len() {
                i += 1;
                statement.push(' ');
                statement.push_str(&code(lines[i]));
            }
            let from = statement.rsplit_once("from").map(|(_, from)| from.trim().trim_end_matches(';').trim());
            if matches!(from, Some("\"corten\"" | "'corten'")) {
                let Some((_, rest)) = statement.split_once('{') else {
                    return Err((start + 1, by_name.into()));
                };
                let names = rest.split_once('}').map_or(rest, |(names, _)| names);
                for name in names.split(',').filter_map(|name| name.split(" as ").next()).map(str::trim) {
                    if !name.is_empty() && !imported.iter().any(|n| n == name) {
                        imported.push(name.to_string());
                    }
                }
            }
        } else if line.contains("import(") && named(&line) {
            return Err((i + 1, by_name.into()));
        }
        i += 1;
    }
    Ok(imported)
}

/// The handlers of a script, every top-level `export function` with its JSDoc, and its groups.
/// Errors carry the 1-based line.
#[cfg(test)]
pub fn parse(source: &str) -> Result<(Vec<Handler>, Vec<ArgGroup>), (usize, String)> {
    parse_all(source).map(|(handlers, groups, ..)| (handlers, groups))
}

/// A script's handlers, groups and the classes it imports from `corten/events` when it runs.
type Parsed = (Vec<Handler>, Vec<ArgGroup>, Vec<String>, Vec<String>);

/// A line of an import without its comments (`// ..` to the end, `/* .. */`), which may sit
/// between the names.
fn without_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find('/') {
        match rest[at + 1..].chars().next() {
            Some('/') => {
                out.push_str(&rest[..at]);
                return out.trim_end().to_string();
            }
            Some('*') => {
                out.push_str(&rest[..at]);
                rest = rest[at + 2..].split_once("*/").map_or("", |(_, after)| after);
            }
            _ => {
                out.push_str(&rest[..=at]);
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out.trim_end().to_string()
}

/// Corten's modules a script imports by name, each with the module it is served as (corten's
/// `IMPORTED`): `corten/keys` (`shortcut`) and `corten/read` (`read`). Each is served only to apps
/// with a listed script that imports it, and preloaded with that script like a sibling.
const OWN: &[(&str, &str)] = &[("corten/keys", "corten-keys"), ("corten/read", "corten-read")];

/// The module a static import names when it is a script of the same directory:
/// `import { a } from "./stripe.js";` and `import "./stripe.js";` are `stripe`. Another path (a
/// static file, `../app.js`) or a bare name (`corten`) is not one.
fn sibling(statement: &str) -> Option<String> {
    let rest = statement.rsplit_once(" from ").map_or_else(|| statement.trim_start_matches("import"), |(_, r)| r).trim();
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let specifier = &rest[1..1 + rest[1..].find(quote)?];
    let stem = specifier.strip_prefix("./")?.strip_suffix(".js")?;
    let plain = !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.');
    plain.then(|| stem.to_string())
}

/// [`parse`], the classes the script imports from `corten/events` when it runs, and the script
/// modules of its directory it imports ([`sibling`]).
fn parse_all(source: &str) -> Result<Parsed, (usize, String)> {
    let lines: Vec<&str> = source.lines().collect();
    // Raw JSDoc types first: a typedef may come after the handler that uses it.
    /// An export: its name, its parameters' names and JSDoc types, its description.
    struct Raw {
        name: String,
        params: Vec<(String, String)>,
        doc: String,
    }
    /// A `@typedef`: its name, type, `@property` lines, description and line.
    struct Typedef {
        name: String,
        ty: String,
        props: Vec<(String, String)>,
        doc: String,
        line: usize,
    }
    let mut raw: Vec<Raw> = Vec::new();
    let mut typedefs: Vec<Typedef> = Vec::new();
    let mut events: Vec<(String, String)> = Vec::new();
    // `@typedef {import("../types/app").SortBy} SortBy` and `@typedef {"a" | "b"} Mode`: a
    // handler parameter of that name is the type it names.
    let mut aliases: Vec<(String, String)> = Vec::new();
    // `/** @import { SetListing } from "../types/app" */`: a name for a declaration
    // `corten::types` writes, by the name it has there (local, declared).
    let mut generated: Vec<(String, String)> = Vec::new();
    let mut imports: Vec<String> = Vec::new();
    let mut siblings: Vec<String> = Vec::new();
    let mut doc: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        // A plain comment: an import in it is not one.
        if trimmed.starts_with("/*") && !trimmed.starts_with("/**") {
            while !lines[i].contains("*/") && i + 1 < lines.len() {
                i += 1;
            }
            doc = None;
            i += 1;
            continue;
        }
        if trimmed.starts_with("/**") {
            let mut block = String::new();
            let start = i;
            loop {
                block.push_str(lines[i]);
                block.push('\n');
                if lines[i].contains("*/") {
                    break;
                }
                i += 1;
                if i == lines.len() {
                    return Err((start + 1, "unclosed /** comment".into()));
                }
            }
            // `/** @import { Saved } from "corten/events" */`: a type-only import of typed events,
            // which types parameters as an import statement does (it serves nothing).
            if jsdoc_namespace_import(&block, "corten/events") {
                return Err((
                    start + 1,
                    "import typed events by name: /** @import { RowToggled } from \"corten/events\" */".into(),
                ));
            }
            generated.extend(jsdoc_generated_imports(&block));
            if let Some(names) = jsdoc_import(&block, "corten/events") {
                for name in names {
                    let (class, local) =
                        name.split_once(" as ").map_or((name.as_str(), name.as_str()), |(c, l)| (c.trim(), l.trim()));
                    events.push((local.to_string(), class.to_string()));
                }
            }
            if let Some((name, ty)) = tag_type(&block, "@typedef") {
                match ty.strip_prefix("import(\"corten/events\").") {
                    Some(class) => events.push((name, class.trim().to_string())),
                    // A name for another type (a generated declaration, a set of names, or another
                    // typedef): parameters typed by it are typed by what it names.
                    // Any type but an object's (`{ a: T }` or `object` with `@property`s) is one: `Tab | null`
                    // and `Tab[]` are checked where a parameter names them, as they are written there.
                    // A generic one (`@template`) is a definition of its own (`Holds<Row, El>`), not
                    // a name for another type.
                    None if object_literal(&ty).is_none()
                        && !matches!(ty.trim(), "object" | "Object")
                        && !has_tag(&block, "@template") =>
                    {
                        aliases.push((name, ty))
                    }
                    None => typedefs.push(Typedef {
                        name,
                        ty,
                        props: tag_types(&block, "@property"),
                        doc: description(&block),
                        line: start + 1,
                    }),
                }
                doc = None;
            } else {
                doc = Some(block);
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with("import ") || trimmed.starts_with("import{") {
            let start = i;
            let mut statement = without_comments(trimmed);
            // Ends at its `from`, a `;`, or the closing quote of an import with neither.
            while !statement.contains(" from ") && !statement.ends_with([';', '"', '\'']) && i + 1 < lines.len() {
                i += 1;
                statement.push(' ');
                statement.push_str(&without_comments(lines[i].trim()));
            }
            if let Some(name) = sibling(&statement).filter(|n| !siblings.contains(n)) {
                siblings.push(name);
            }
            // `corten/keys` is served as the module `corten-keys` (and `corten/read` as
            // `corten-read`), only to apps with a script that imports it, and preloaded with that
            // script like a sibling.
            for (specifier, module) in OWN {
                if (statement.contains(&format!("\"{specifier}\"")) || statement.contains(&format!("'{specifier}'")))
                    && !siblings.iter().any(|s| s == module)
                {
                    siblings.push(module.to_string());
                }
            }
            if statement.contains("\"corten/events\"") || statement.contains("'corten/events'") {
                let names = statement.split_once('{').and_then(|(_, rest)| rest.split_once('}')).map(|(names, _)| names);
                let Some(names) = names else {
                    return Err((start + 1, "import typed events by name: import { RowToggled } from \"corten/events\";".into()));
                };
                for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    let (class, local) = name.split_once(" as ").map_or((name, name), |(c, l)| (c.trim(), l.trim()));
                    events.push((local.to_string(), class.to_string()));
                    if !imports.iter().any(|c| c == class) {
                        imports.push(class.to_string());
                    }
                }
            }
            doc = None;
            i += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix("export ") {
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("async ").map(str::trim_start).unwrap_or(rest);
            let Some(rest) = rest.strip_prefix("function ") else {
                return Err((
                    i + 1,
                    "a handler module exports only functions, `export function name(a, b) { .. }`; keep other code unexported"
                        .into(),
                ));
            };
            let start = i;
            let mut head = rest.to_string();
            while !head.contains(')') {
                i += 1;
                if i == lines.len() {
                    return Err((start + 1, "expected ) to end the parameter list".into()));
                }
                head.push(' ');
                head.push_str(lines[i].trim());
            }
            let (name, params) = head.split_once('(').ok_or((start + 1, "expected ( after the function name".to_string()))?;
            let name = name.trim().trim_start_matches('*').trim();
            let params = &params[..params.find(')').unwrap_or(params.len())];
            if raw.iter().any(|h| h.name == name) {
                return Err((start + 1, format!("{name} is exported twice")));
            }
            let jsdoc = doc.take().unwrap_or_default();
            let types = tag_types(&jsdoc, "@param");
            let mut list = Vec::new();
            for param in params.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                if !param.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
                    return Err((
                        start + 1,
                        format!("{name}: parameters are plain names (no destructuring, defaults or ...rest): {param}"),
                    ));
                }
                let Some(ty) = types.iter().find(|(n, _)| n == param).map(|(_, t)| t) else {
                    return Err((
                        start + 1,
                        format!(
                            "{name}({params}): give {param} a type in the JSDoc above it, /** @param {{HTMLElement}} {param} */"
                        ),
                    ));
                };
                list.push((param.to_string(), ty.clone()));
            }
            raw.push(Raw { name: name.to_string(), params: list, doc: description(&jsdoc) });
            i += 1;
            continue;
        }
        if !trimmed.is_empty() && !trimmed.starts_with("//") {
            doc = None;
        }
        i += 1;
    }

    // A typedef is a group when one of its properties is not JSON: something only the browser
    // has (an element, an event, a signal) or a catalog message; one of plain values stays a
    // JSON value.
    let event_of = |ty: &str| events.iter().find(|(local, _)| local == ty).map(|(_, class)| class.clone());
    // What a type names once every typedef of a typedef is followed (at most one step per alias,
    // so a cycle ends).
    let resolve = |ty: &str| {
        let mut ty = ty.trim().to_string();
        for _ in 0..=aliases.len() {
            match aliases.iter().find(|(local, _)| *local == ty) {
                Some((_, aliased)) => ty = aliased.trim().to_string(),
                None => break,
            }
        }
        ty
    };
    // A type with each alias inside it written out (`Tab[]` as `import("../types/app").Tab[]`), so
    // a generated declaration or a set of names is seen wherever it is. Each alias is written out
    // once, before any type is read.
    let expanded = expand_all(&aliases);
    let expand = |ty: &str| {
        substitute(&resolve(ty), &mut |word| expanded.iter().find(|(local, _)| local == word).map(|(_, to)| to.clone()))
    };
    let plain_type = |ty: &str| {
        // A view's, a row's or a screen's name in `Holds<Row, ..>`, `FeedUrl<Level>` and
        // `ScreenUrl<SetListing>` is the name itself.
        let resolved = resolve(ty);
        let named = ["Holds<", "FeedUrl<", "ScreenUrl<"].iter().any(|p| resolved.starts_with(p));
        let ty = if named { resolved } else { expand(ty) };
        let param = param_type(&ty);
        // A feed's rows and a screen's data name the generated declaration, never a type the
        // script declares itself: that would match the Rust type by name whatever its shape.
        // Aliases and renamed imports name the Rust type the declaration was written from.
        for (url, named, kind, field) in [
            ("FeedUrl<", Param::Feed as fn(String) -> Param, "a feed's rows", "rows"),
            ("ScreenUrl<", Param::Screen as fn(String) -> Param, "a screen's data", "data"),
        ] {
            if let (Some(inner), Param::Feed(_) | Param::Screen(_)) =
                (unwrap_parens(&ty).strip_prefix(url).and_then(|t| t.strip_suffix('>')), &param)
            {
                let inner = inner.trim();
                let resolved = resolve(inner);
                let imported = generated.iter().find(|(local, _)| *local == resolved).map(|(_, name)| name.clone());
                return match generated_import(&resolved).map(|(_, name)| name.to_string()).or(imported) {
                    Some(name) => named(name),
                    None => Param::Unreadable(format!(
                        "{url}{inner}>: {kind} is the declaration corten::types writes for the route's {field}, import(\"../types/app\").Name, written there, imported from there (/** @import {{ Name }} from \"../types/app\" */) or named by a @typedef of it (/** @typedef {{import(\"../types/app\").Name}} Name */); a type the script declares itself is matched by its name alone, whatever its shape"
                    )),
                };
            }
        }
        match param {
            Param::Any => event_of(&ty).map_or(Param::Any, Param::Event),
            other => other,
        }
    };
    // Whether a type names something only the browser supplies (an element, an event, a signal).
    // A name the script defines itself (a JSON `Node` tree) is not the DOM's; a group, a message
    // and a format are not JSON, whatever shape they are in.
    let own: Vec<String> = typedefs.iter().map(|t| t.name.clone()).chain(aliases.iter().map(|(n, _)| n.clone())).collect();
    let browser = |ty: &str, groups: &[ArgGroup]| {
        type_words(ty).iter().any(|w| {
            let w = w.as_str();
            groups.iter().any(|g| g.name == w)
                || events.iter().any(|(local, _)| local == w)
                || (!own.iter().any(|o| o == w)
                    && (dom::ELEMENTS.contains(&w) || dom::EVENTS.contains(&w) || BROWSER.contains(&w)))
        })
    };
    let union_error = |what: &str, ty: &str| {
        format!("{what}: a value that is one of several names ({ty}) is a Rust enum the markup passes: derive ToJson on it and type it with its generated declaration, import(\"../types/app\").Name")
    };
    let mut groups = Vec::new();
    let mut unions: Vec<(String, (usize, String))> = Vec::new();
    // A group's field no call is checked against: (group, line, field, type), its advice written
    // once every group is known, so a field typed by a group declared after it reads as one.
    let mut unchecked_fields: Vec<(String, usize, String, String)> = Vec::new();
    // Typedefs of plain values, each with its properties' types joined, so a handler that takes
    // one with a generated declaration in it is refused as one written inline is.
    let mut plain: Vec<(String, String)> = Vec::new();
    for Typedef { name, ty, mut props, doc, line } in typedefs {
        if let Some(fields) = object_literal(&ty) {
            props = fields;
        } else if !matches!(ty.as_str(), "object" | "Object") {
            continue;
        }
        let fields: Vec<(String, Param)> = props.iter().map(|(n, t)| (n.clone(), plain_type(t))).collect();
        // Only a group is checked: a typedef of plain values (one the script keeps for itself, or
        // a JSON value a handler takes) is the script's to type.
        // (A generated declaration the call could not be checked against does not make one: an
        // unreadable `FeedUrl` does, as any feed's URL.)
        let group = fields
            .iter()
            .zip(&props)
            .any(|((_, p), (_, t))| not_json(p) && !(matches!(p, Param::Unreadable(_)) && mentions_generated(&expand(t))));
        if !group {
            plain.push((name.clone(), props.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(", ")));
            continue;
        }
        // A set of names, or a type a call cannot be checked against, in a group is refused only
        // when a handler takes the group: a typedef the script keeps for itself (its own state,
        // with an element in it) is the script's to type.
        if let Some((field, ty)) = props.iter().find(|(_, t)| holds_names_union(&expand(t))) {
            unions.push((name.clone(), (line, union_error(&format!("{name}: {field}"), ty))));
        }
        if let Some((_, Param::Unreadable(why))) = fields.iter().find(|(_, p)| matches!(p, Param::Unreadable(_))) {
            unions.push((name.clone(), (line, why.clone())));
        }
        if let Some(((field, _), (_, t))) =
            fields.iter().zip(&props).find(|((_, p), (_, t))| *p == Param::Any && resolve(t) != UNKNOWN)
        {
            unchecked_fields.push((name.clone(), line, field.clone(), t.clone()));
        }
        for (field, _) in &fields {
            if !field.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                || !field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                return Err((line, format!("{name}: a group's properties are plain names, and {field} is not")));
            }
        }
        groups.push(ArgGroup { name, fields, doc });
    }
    for (name, line, field, t) in unchecked_fields {
        let why = format!("{name}: {field}: {}", unchecked(&t, &expand(&t), browser(&expand(&t), &groups)));
        unions.push((name, (line, why)));
    }
    // The typedefs a handler cannot take in any shape (`P`, `P | null`, `P[]`, or inside another
    // typedef of plain values): one of plain values that holds a generated declaration or a set of
    // names, and a group with a set of names. Followed through typedefs that hold them.
    let mut bad: Vec<(String, String)> = Vec::new();
    for (name, written) in &plain {
        let fields = expand(written);
        if holds_names_union(&fields) {
            bad.push((name.clone(), union_error(name, written.trim())));
        } else if mentions_generated(&fields) {
            bad.push((name.clone(), format!("{name} holds a generated declaration in a shape the call is not checked against; take the generated type itself (import(\"../types/app\").Name), or derive ToJson on a Rust type for the whole value and take its declaration")));
        }
    }
    for (group, (_, why)) in &unions {
        bad.push((group.clone(), why.clone()));
    }
    // Each typedef's names, read once.
    let words: Vec<(&String, Vec<String>)> = plain.iter().map(|(name, fields)| (name, type_words(&expand(fields)))).collect();
    loop {
        let found = words.iter().find_map(|(name, words)| {
            if bad.iter().any(|(b, _)| b == *name) {
                return None;
            }
            let held = words.iter().find_map(|w| bad.iter().find(|(b, _)| b == w).cloned())?;
            Some(((*name).clone(), format!("{name} holds {}: {}", held.0, held.1)))
        });
        match found {
            Some(entry) => bad.push(entry),
            None => break,
        }
    }
    let mut handlers = Vec::new();
    for Raw { name, params, doc } in raw {
        let mut list = Vec::new();
        for (param, ty) in params {
            let ty = ty.trim().to_string();
            // A name from a fixed set, passed by the markup, is a Rust enum whose declaration
            // `corten::types` generates: the call is then checked, and a renamed variant fails to
            // build. A string literal union would take any value.
            let named = resolve(&ty);
            let expanded = expand(&ty);
            let refused = |why: String| Param::Refused(format!("{name}: {param}: {why}"));
            let resolved = if holds_names_union(&expanded) {
                Param::Refused(union_error(&format!("{name}: {param}"), &ty))
            } else if groups.iter().any(|g| g.name == named) {
                match unions.iter().find(|(group, _)| *group == named) {
                    Some((_, (_, why))) => refused(why.clone()),
                    None => Param::Group(named.clone()),
                }
            } else {
                match plain_type(&ty) {
                    Param::Unreadable(why) if expanded != ty => refused(format!("{ty}, which is {why}")),
                    Param::Unreadable(why) => refused(why),
                    // A generated declaration in a shape the call is not checked against (inside
                    // a list with `null`, a tuple, a typedef of plain values) rather than any value.
                    Param::Any => match type_words(&expanded).into_iter().find_map(|w| bad.iter().find(|(b, _)| *b == w)) {
                        Some((_, why)) => refused(why.clone()),
                        None if mentions_generated(&expanded) => refused(format!("{ty} holds a generated declaration in a shape the call is not checked against; take the generated type itself (import(\"../types/app\").Name), or derive ToJson on a Rust type for the whole value and take its declaration")),
                        None if named == UNKNOWN => Param::Any,
                        None => refused(unchecked(&ty, &expanded, browser(&expanded, &groups))),
                    },
                    other => other,
                }
            };
            list.push((param, resolved));
        }
        handlers.push(Handler { name, params: list, doc });
    }
    // `import("corten/keys")` in a function body needs the module served too. Any quoted
    // `corten/keys` counts, the rule corten's startup check applies to a served script; the same
    // for `corten/read`.
    let code = crate::comments::strip(source);
    for (specifier, module) in OWN {
        if !siblings.iter().any(|s| s == module) && names_module(&code, specifier) {
            siblings.push(module.to_string());
        }
    }
    Ok((handlers, groups, imports, siblings))
}

/// Whether a script's code (comments stripped) names `specifier` (`corten/keys`) in quotes or
/// backticks.
fn names_module(code: &str, specifier: &str) -> bool {
    ['"', '\'', '`'].iter().any(|q| code.contains(&format!("{q}{specifier}{q}")))
}

/// The first sibling a library's script imports by a name its prefix does not start, which the
/// page would not find; `corten/keys` and `corten/read` are Corten's and are exempt.
fn unprefixed<'a>(prefix: &str, siblings: &'a [String]) -> Option<&'a str> {
    siblings.iter().map(String::as_str).find(|s| !OWN.iter().any(|(_, m)| s == m) && !s.starts_with(&format!("{prefix}.")))
}

/// Each alias written out, with the aliases inside it written out too: `Tabs = Tab[]` and
/// `Maybe = Tabs | null` make `Maybe` `(import("../types/app").Tab[]) | null`. Aliases that refer
/// to each other (a recursive `Json`, `Tree = Leaf | Forest` and `Forest = Tree[]`) cannot be
/// written out; each is written with all of their types joined where one of them is named, so
/// what any of them holds is seen in each. One past 64 KB written out goes into another as a
/// short type that holds the same for the checks (`stand_in`), so the work is one pass over each
/// alias however they refer to each other.
fn expand_all(aliases: &[(String, String)]) -> Vec<(String, String)> {
    const CAP: usize = 64 * 1024;
    let index = |word: &str| aliases.iter().position(|(local, _)| local == word);
    let refs: Vec<Vec<usize>> = aliases.iter().map(|(_, ty)| type_words(ty).iter().filter_map(|w| index(w)).collect()).collect();
    // What another alias writes in for each one: its expansion, or a stand-in past the cap.
    let mut inner: Vec<Option<String>> = vec![None; aliases.len()];
    let mut done: Vec<Option<String>> = vec![None; aliases.len()];
    // Each set of aliases that refer to each other comes after every set it refers to.
    for set in cycles(&refs) {
        let outs: Vec<String> = {
            let mut outside = |word: &str| index(word).filter(|j| !set.contains(j)).and_then(|j| inner[j].clone());
            let cyclic = set.len() > 1 || refs[set[0]].contains(&set[0]);
            if cyclic {
                let joined = set
                    .iter()
                    .map(|&i| format!("({})", substitute(aliases[i].1.trim(), &mut outside)))
                    .collect::<Vec<_>>()
                    .join(" | ");
                set.iter()
                    .map(|&i| {
                        substitute(aliases[i].1.trim(), &mut |word| match index(word) {
                            Some(j) if set.contains(&j) => Some(joined.clone()),
                            _ => outside(word),
                        })
                    })
                    .collect()
            } else {
                vec![substitute(aliases[set[0]].1.trim(), &mut outside)]
            }
        };
        for (&i, out) in set.iter().zip(outs) {
            inner[i] = Some(if out.len() > CAP { stand_in(&out) } else { out.clone() });
            done[i] = Some(out);
        }
    }
    aliases.iter().zip(done).map(|((name, _), out)| (name.clone(), out.unwrap_or_default())).collect()
}

/// The sets of aliases that refer to each other (Tarjan's algorithm), each after every set its
/// aliases refer to: an alias that is in no cycle is a set of its own.
fn cycles(refs: &[Vec<usize>]) -> Vec<Vec<usize>> {
    struct Walk<'a> {
        refs: &'a [Vec<usize>],
        order: Vec<Option<usize>>,
        low: Vec<usize>,
        open: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        sets: Vec<Vec<usize>>,
    }
    fn visit(w: &mut Walk, v: usize) {
        w.order[v] = Some(w.next);
        w.low[v] = w.next;
        w.next += 1;
        w.stack.push(v);
        w.open[v] = true;
        for k in 0..w.refs[v].len() {
            let to = w.refs[v][k];
            match w.order[to] {
                None => {
                    visit(w, to);
                    w.low[v] = w.low[v].min(w.low[to]);
                }
                Some(at) if w.open[to] => w.low[v] = w.low[v].min(at),
                Some(_) => {}
            }
        }
        if w.order[v] == Some(w.low[v]) {
            let mut set = Vec::new();
            while let Some(to) = w.stack.pop() {
                w.open[to] = false;
                set.push(to);
                if to == v {
                    break;
                }
            }
            w.sets.push(set);
        }
    }
    let n = refs.len();
    let mut w =
        Walk { refs, order: vec![None; n], low: vec![0; n], open: vec![false; n], stack: Vec::new(), next: 0, sets: Vec::new() };
    for v in 0..n {
        if w.order[v].is_none() {
            visit(&mut w, v);
        }
    }
    w.sets
}

/// A short type that holds what a long one does for the checks that read it: a string literal
/// when it holds a set of names, a generated declaration when it holds one, and each name it
/// refers to (a typedef of plain values that is refused is refused inside it too).
fn stand_in(ty: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if holds_names_union(ty) {
        parts.push("\"...\"".into());
    }
    if mentions_generated(ty) {
        parts.push("import(\"../types/app\").Written".into());
    }
    let mut seen = std::collections::HashSet::new();
    for word in type_words(ty) {
        if seen.insert(word.clone()) {
            parts.push(word);
        }
    }
    format!("({})", parts.join(" | "))
}

/// `ty` with each name `to` gives a type for written as that type, in parentheses where it holds a
/// `|`, `[` or `<`, so `Mode | null` stays one set and `null`, and `Tabs[]` a list of it. Left as
/// they are: a name after a `.` (not a spread's `...`), an object's key or a label
/// (`{ Tab: string }`, `[first: Tab]`), an arrow function's parameter name and type parameter
/// (`(Tab) => void`, `<T>(x: T) => T`), and text in quotes.
fn substitute(ty: &str, to: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let chars: Vec<char> = ty.chars().collect();
    let arrow = ty.contains("=>");
    let in_params = if arrow { arrow_params(&chars) } else { Vec::new() };
    let declared = if arrow { type_params(&chars) } else { Vec::new() };
    let mut out = String::with_capacity(ty.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '"' | '\'') {
            let end = quote_end(&chars, i);
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        // A template literal's text stays; the types in its `${..}` are written out.
        if c == '`' {
            let end = quote_end(&chars, i);
            for (text, ty) in template_parts(&chars[i..end]) {
                out.push_str(&text);
                if let Some(ty) = ty {
                    out.push_str(&substitute(&ty, to));
                }
            }
            i = end;
            continue;
        }
        if !word_char(c) {
            out.push(c);
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && word_char(chars[i]) {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        let (lead, after_dot) = lead(&chars, start);
        let mut next = chars[i..].iter().filter(|c| !c.is_whitespace());
        let follow = next.next().copied();
        let colon = match follow {
            Some(':') => true,
            Some('?') => next.next() == Some(&':'),
            _ => false,
        };
        let key = colon && matches!(lead, None | Some('{' | ',' | ';' | '(' | '['));
        let param_name = in_params.get(start).copied().unwrap_or(false)
            && matches!(lead, Some('(' | ','))
            && matches!(follow, Some(')' | ',' | '?' | ':' | '='));
        let skip = after_dot || key || param_name || declared.contains(&word);
        match (!skip).then(|| to(&word)).flatten() {
            Some(target) if target.contains(['|', '[', '<']) => {
                out.push('(');
                out.push_str(&target);
                out.push(')');
            }
            Some(target) => out.push_str(&target),
            None => out.push_str(&word),
        }
    }
    out
}

/// A template literal type (with its backticks) as its text, each followed by the type in the
/// `${..}` after it: `\`item-${Mode}\`` is (`\`item-${`, `Mode`), (`}\``, none).
fn template_parts(chars: &[char]) -> Vec<(String, Option<String>)> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && chars.get(i + 1) == Some(&'{') {
            text.push_str("${");
            let mut depth = 1;
            let start = i + 2;
            let mut j = start;
            while j < chars.len() {
                match chars[j] {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            parts.push((std::mem::take(&mut text), Some(chars[start..j.min(chars.len())].iter().collect())));
            i = j;
            continue;
        }
        text.push(chars[i]);
        i += 1;
    }
    parts.push((text, None));
    parts
}

/// The word that ends before `at` (past spaces): `readonly` in `readonly [Mode]`.
fn word_before(chars: &[char], at: usize) -> String {
    let end = chars[..at].iter().rposition(|c| !c.is_whitespace()).map_or(0, |p| p + 1);
    let start = chars[..end].iter().rposition(|&c| !word_char(c)).map_or(0, |p| p + 1);
    chars[start..end].iter().collect()
}

/// A character of a name.
fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Where the quoted text starting at `i` ends (after its closing quote).
fn quote_end(chars: &[char], i: usize) -> usize {
    let mut j = i + 1;
    while j < chars.len() {
        match chars[j] {
            c if c == chars[i] => return j + 1,
            // A template literal's `${..}` may hold quotes of its own, backticks included.
            '$' if chars[i] == '`' && chars.get(j + 1) == Some(&'{') => j = expression_end(chars, j + 2),
            _ => j += 1,
        }
    }
    chars.len()
}

/// The index past the `}` that closes a template literal's `${` (its text starting at `j`).
fn expression_end(chars: &[char], mut j: usize) -> usize {
    let mut depth = 1;
    while j < chars.len() {
        match chars[j] {
            '"' | '\'' | '`' => j = quote_end(chars, j),
            '{' => (depth, j) = (depth + 1, j + 1),
            '}' if depth == 1 => return j + 1,
            '}' => (depth, j) = (depth - 1, j + 1),
            _ => j += 1,
        }
    }
    chars.len()
}

/// What comes before the text at `start`, past spaces and a spread's `...`, and whether it
/// follows a `.` (a property's name, `import("..").Tab`).
fn lead(chars: &[char], start: usize) -> (Option<char>, bool) {
    let mut before = chars[..start].iter().rev().copied().filter(|c| !c.is_whitespace()).peekable();
    let dots = before.clone().take(3).filter(|&c| c == '.').count();
    match (before.peek().copied(), dots) {
        (Some('.'), 3) => (before.nth(3), false),
        (Some('.'), _) => (Some('.'), true),
        (other, _) => (other, false),
    }
}

/// For each character, whether the parentheses nearest around it are an arrow function's
/// parameters: `(a: T) => U`.
fn arrow_params(chars: &[char]) -> Vec<bool> {
    let mut close = vec![usize::MAX; chars.len()];
    let mut stack = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' | '\'' | '`' => {
                i = quote_end(chars, i);
                continue;
            }
            '(' => stack.push(i),
            ')' => {
                if let Some(open) = stack.pop() {
                    close[open] = i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let mut out = vec![false; chars.len()];
    let mut open: Vec<bool> = Vec::new();
    i = 0;
    while i < chars.len() {
        if matches!(chars[i], '"' | '\'' | '`') {
            let end = quote_end(chars, i);
            let now = open.last() == Some(&true);
            out[i..end].iter_mut().for_each(|o| *o = now);
            i = end;
            continue;
        }
        match chars[i] {
            '(' => {
                let end = close[i];
                let arrow =
                    end != usize::MAX && chars[end + 1..].iter().copied().filter(|c| !c.is_whitespace()).take(2).eq(['=', '>']);
                open.push(arrow);
            }
            ')' => {
                open.pop();
            }
            _ => {}
        }
        out[i] = open.last() == Some(&true);
        i += 1;
    }
    out
}

/// The names `<T, U extends X>` declares before an arrow function's parameters. One pass to pair
/// the brackets (`=>` closes none), then one over each pair followed by `(`.
fn type_params(chars: &[char]) -> Vec<String> {
    let mut pairs = Vec::new();
    let mut open = Vec::new();
    for (j, &c) in chars.iter().enumerate() {
        match c {
            '<' => open.push(j),
            '>' if j > 0 && chars[j - 1] == '=' => {}
            '>' => {
                if let Some(i) = open.pop() {
                    pairs.push((i, j));
                }
            }
            _ => {}
        }
    }
    let mut names = Vec::new();
    for (i, end) in pairs {
        if chars[end + 1..].iter().find(|c| !c.is_whitespace()) != Some(&'(') {
            continue;
        }
        let mut depth = 0;
        let mut part = String::new();
        for c in chars[i + 1..end].iter().copied().chain([',']) {
            match c {
                '<' | '(' | '[' | '{' => depth += 1,
                '>' | ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    let name: String = part.trim().chars().take_while(|&c| word_char(c)).collect();
                    if !name.is_empty() {
                        names.push(name);
                    }
                    part.clear();
                    continue;
                }
                _ => {}
            }
            part.push(c);
        }
    }
    names
}

/// The names a type refers to: not one after a `.`, an object's key or text in quotes.
fn type_words(ty: &str) -> Vec<String> {
    let mut words = Vec::new();
    substitute(ty, &mut |word| {
        words.push(word.to_string());
        None
    });
    words
}

/// True when a comment block has `tag` as a tag of its own (at the start of a line).
fn has_tag(block: &str, tag: &str) -> bool {
    block.lines().any(|line| line.trim().trim_start_matches("/**").trim_start_matches('*').trim().starts_with(tag))
}

/// True for a type that is not written as JSON: one only the browser can supply (an element or
/// several, an event, a signal), a catalog message (`Message<..>`, its own `%[..]` form) or a
/// format (`NumberFormat`, `MoneyFormat`, `DateFormat`: `%{..}`).
fn not_json(param: &Param) -> bool {
    match param {
        Param::Checked(path) => {
            path.starts_with("ts::Message")
                || path.ends_with("Format")
                || path.starts_with("el::")
                || path.starts_with("ts::Holds")
                || path.starts_with("ev::")
                || path.starts_with("ts::Array")
                || path.starts_with("ts::Map")
                || path == "ts::AbortSignal"
        }
        Param::Event(_) | Param::Group(_) | Param::Feed(_) | Param::Screen(_) | Param::Unreadable(_) | Param::Refused(_) => true,
        Param::Generated { .. } | Param::Any => false,
    }
}

/// The path and type that `import("../types/app").SortBy` names, from the declarations
/// `corten::types` writes (a path ending in `types/app`).
fn generated_import(ty: &str) -> Option<(&str, &str)> {
    let rest = ty.trim().strip_prefix("import(")?;
    let (path, name) = rest.split_once(").")?;
    let path = path.trim().trim_matches(['"', '\'']);
    let name = name.trim();
    let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (generated_path(path) && plain).then_some((path, name))
}

/// The path of the declarations `corten::types` writes: `types/app` as whole segments,
/// with an optional extension.
fn generated_path(path: &str) -> bool {
    let path = path.strip_suffix(".js").or_else(|| path.strip_suffix(".d.ts")).unwrap_or(path);
    path == "types/app" || path.ends_with("/types/app")
}

/// True for a type that names a generated declaration inside another (`Tab[]`, `Tab | null`, an
/// optional `Tab=`, `Page<Tab>`): the call could not be checked against it, so it is refused
/// rather than taking any value.
fn mentions_generated(ty: &str) -> bool {
    ty.match_indices("import(").any(|(at, _)| {
        let rest = &ty[at + "import(".len()..];
        let path = rest.split(')').next().unwrap_or("").trim().trim_matches(['"', '\'']);
        generated_path(path)
    })
}

/// True for a type with a set of names anywhere in it: a string literal outside a generated
/// declaration's path (`import("../types/app")`) and a catalog message's argument names
/// (`Message<"count">`), so `"a" | "b"`, `Mode[] | null`, `[Mode, number]`, `{ m: Mode }` and
/// `Record<Mode, number>` are all refused, however they are written: such a value takes any text.
/// A literal that names a key is not one: an object's (`{ "aria-label": string }`), an indexed
/// type's (`HTMLElementTagNameMap["dialog" | "details"]`) and the keys or members `Pick`, `Omit`
/// and `Exclude` take after the type (`Pick<Opts, "a">`; `Extract<string, "a" | "b">` is the set).
/// A template literal is a pattern of text and is left to `tsc`, but a set in its `${..}`
/// (`\`${Mode}\``) is one. One pass over the type.
fn holds_names_union(ty: &str) -> bool {
    /// An open bracket: what closes it, and what a literal directly in it is.
    enum Frame {
        Paren,
        /// `T[..]`: its keys.
        Index,
        /// `[..]`, `{..}`, or a generic's `<..>` whose arguments are types.
        Types(char),
        /// `Pick<T, ..>` and its kind: the arguments after the first are keys or members.
        Keys(usize),
    }
    let chars: Vec<char> = ty.chars().collect();
    let mut stack: Vec<Frame> = Vec::new();
    let mut word = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if word_char(c) {
            word.push(c);
            i += 1;
            continue;
        }
        let name = std::mem::take(&mut word);
        // `import("..")` and `Message<..>` with what is in them, spaces before the bracket or not.
        let mut c = c;
        if c.is_whitespace() && matches!(name.as_str(), "import" | "Message") {
            let next = chars[i..].iter().position(|c| !c.is_whitespace()).map_or(chars.len(), |p| i + p);
            if matches!((name.as_str(), chars.get(next)), ("import", Some('(')) | ("Message", Some('<'))) {
                i = next;
                c = chars[i];
            }
        }
        let skip = match (name.as_str(), c) {
            ("import", '(') => Some(('(', ')')),
            ("Message", '<') => Some(('<', '>')),
            _ => None,
        };
        if let Some((open, close)) = skip {
            let mut depth = 0;
            while i < chars.len() {
                match chars[i] {
                    '"' | '\'' | '`' => {
                        i = quote_end(&chars, i);
                        continue;
                    }
                    d if d == open => depth += 1,
                    d if d == close => {
                        depth -= 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                let end = quote_end(&chars, i);
                let (lead, _) = lead(&chars, i);
                let mut after = chars[end..].iter().filter(|c| !c.is_whitespace());
                let colon = match after.next() {
                    Some(':') => true,
                    Some('?') => after.next() == Some(&':'),
                    _ => false,
                };
                let key = colon && matches!(lead, None | Some('{' | ',' | ';'));
                let in_keys = match stack.iter().rev().find(|f| !matches!(f, Frame::Paren)) {
                    Some(Frame::Index) => true,
                    Some(Frame::Keys(arg)) => *arg > 0,
                    _ => false,
                };
                if !key && !in_keys {
                    return true;
                }
                i = end;
                continue;
            }
            '`' => {
                let end = quote_end(&chars, i);
                if template_parts(&chars[i..end]).iter().any(|(_, ty)| ty.as_deref().is_some_and(holds_names_union)) {
                    return true;
                }
                i = end;
                continue;
            }
            '(' => stack.push(Frame::Paren),
            '[' => {
                let before = chars[..i].iter().rev().find(|c| !c.is_whitespace());
                // After a type, an index; after a keyword (`readonly [..]`, `extends [..]`), a tuple.
                let keyword = matches!(
                    word_before(&chars, i).as_str(),
                    "readonly" | "extends" | "keyof" | "typeof" | "infer" | "is" | "in" | "as" | "unique"
                );
                let indexed = !keyword && before.is_some_and(|&b| word_char(b) || matches!(b, ']' | ')' | '>'));
                // `T[]` is a list of T, and `T[..]` one of its keys.
                let empty = chars[i + 1..].iter().find(|c| !c.is_whitespace()) == Some(&']');
                stack.push(if indexed && !empty { Frame::Index } else { Frame::Types(']') });
            }
            '{' => stack.push(Frame::Types('}')),
            '<' => {
                let generic = if chars[..i].last().is_some_and(|&b| word_char(b)) { name.as_str() } else { "" };
                stack.push(match generic {
                    "Pick" | "Omit" | "Exclude" => Frame::Keys(0),
                    _ => Frame::Types('>'),
                });
            }
            ',' => {
                if let Some(Frame::Keys(arg)) = stack.last_mut() {
                    *arg += 1;
                }
            }
            ')' | ']' | '}' | '>' => {
                // `=>` closes nothing.
                let arrow = c == '>' && i > 0 && chars[i - 1] == '=';
                let closes = match stack.last() {
                    Some(Frame::Paren) => c == ')',
                    Some(Frame::Index) => c == ']',
                    Some(Frame::Types(close)) => c == *close,
                    Some(Frame::Keys(_)) => c == '>',
                    None => false,
                };
                if closes && !arrow {
                    stack.pop();
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

/// `{ rows: HTMLTableRowElement[], all: HTMLInputElement }` as (name, type) pairs.
fn object_literal(ty: &str) -> Option<Vec<(String, String)>> {
    let inner = ty.trim().strip_prefix('{')?.strip_suffix('}')?;
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let bytes: Vec<char> = inner.chars().collect();
    let mut parts = Vec::new();
    for (j, c) in bytes.iter().enumerate() {
        match c {
            '{' | '<' | '(' | '[' => depth += 1,
            '}' | '>' | ')' | ']' => depth -= 1,
            ',' | ';' if depth == 0 => {
                parts.push(bytes[start..j].iter().collect::<String>());
                start = j + 1;
            }
            _ => {}
        }
    }
    parts.push(bytes[start..].iter().collect::<String>());
    for part in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let (name, ty) = part.split_once(':')?;
        out.push((name.trim().trim_end_matches('?').to_string(), ty.trim().to_string()));
    }
    Some(out)
}

/// The `{Type} name` after `tag` in a JSDoc block, once: `@typedef {object} Selection`.
fn tag_type(jsdoc: &str, tag: &str) -> Option<(String, String)> {
    tag_types(jsdoc, tag).into_iter().next()
}

/// `@param {Type} name` (or another `tag`'s) pairs of a JSDoc block, as (name, type).
fn tag_types(jsdoc: &str, tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = jsdoc;
    while let Some(at) = rest.find(tag) {
        rest = &rest[at + tag.len()..];
        let Some(open) = rest.find('{') else { break };
        if !rest[..open].trim().is_empty() {
            continue;
        }
        let mut depth = 0;
        let mut close = None;
        for (j, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + j);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else { break };
        let ty = tidy(rest[open + 1..close].trim());
        rest = &rest[close + 1..];
        let name: String =
            rest.trim_start().chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$').collect();
        out.push((name, ty));
    }
    out
}

/// A JSDoc type with `import ("..") .Name` and `Message <..>` written without the spaces, as the
/// checks read them.
fn tidy(ty: &str) -> String {
    let mut out = ty.to_string();
    // Any run of spaces, tabs or newlines between the parts goes: `import ( "x" ) . Tab`.
    out = import_calls(&out);
    for (left, right) in [(")", "."), ("Message", "<")] {
        out = join(&out, left, right);
    }
    out
}

/// `text` with each `import ( "path" )` written `import("path")`; the path itself is kept as
/// it is.
fn import_calls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("import") {
        let before = rest[..at].chars().last().or_else(|| out.chars().last());
        out.push_str(&rest[..at + "import".len()]);
        rest = &rest[at + "import".len()..];
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        let Some(open) = rest.trim_start().strip_prefix('(') else { continue };
        let open = open.trim_start();
        let Some(quote) = open.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) else { continue };
        let Some(len) = open[1..].find(quote) else { continue };
        let (path, after) = open.split_at(len + 2);
        let Some(after) = after.trim_start().strip_prefix(')') else { continue };
        out.push('(');
        out.push_str(path);
        out.push(')');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `text` with the whitespace between `left` (a word starting where no other word goes on)
/// and a following `right` taken out; an empty `right` takes out any whitespace after `left`.
fn join(text: &str, left: &str, right: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(left) {
        let before = rest[..at].chars().last().or_else(|| out.chars().last());
        let starts_word =
            !left.starts_with(char::is_alphanumeric) || !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
        out.push_str(&rest[..at + left.len()]);
        rest = &rest[at + left.len()..];
        let after = rest.trim_start();
        if starts_word && after.len() < rest.len() && after.starts_with(right) {
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The JSDoc's text before its first tag, on one line.
fn description(jsdoc: &str) -> String {
    let mut text = Vec::new();
    for line in jsdoc.lines() {
        let line = line.trim().trim_start_matches("/**").trim_end_matches("*/").trim().trim_start_matches('*').trim();
        if line.starts_with('@') {
            break;
        }
        if !line.is_empty() {
            text.push(line);
        }
    }
    text.join(" ")
}

/// `ty` without parentheses around all of it: `(Tab)` is `Tab`, and `(A) | (B)` stays as it is.
fn unwrap_parens(mut ty: &str) -> &str {
    while let Some(inner) = ty.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut depth = 0i32;
        let whole = inner.chars().all(|c| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            depth >= 0
        });
        if !whole {
            break;
        }
        ty = inner.trim();
    }
    ty
}

/// `Name` of a type that is all one `Name<..>` (`CustomEvent<{ f: () => void }>`), and nothing
/// for a union or an index that only starts with one (`CustomEvent<T> | KeyboardEvent`,
/// `CustomEvent<T>["detail"]`), which are other types. Brackets in a quoted string
/// (`CustomEvent<{ op: ">" }>`) are text, not brackets.
fn generic_name(ty: &str) -> Option<&str> {
    let (name, _) = ty.split_once('<')?;
    let name = name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
        return None;
    }
    let mut depth = 0usize;
    let mut previous = ' ';
    let mut quote = None;
    for (i, c) in ty.char_indices().skip(name.len()) {
        match (quote, c) {
            (Some(q), c) if c == q && previous != '\\' => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '<') => depth += 1,
            // `=>` is an arrow in a function type, not a closing bracket.
            (None, '>') if previous != '=' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return (i + 1 == ty.len()).then_some(name);
                }
            }
            _ => {}
        }
        previous = c;
    }
    None
}

/// The one JSDoc type a markup call passes any JSON value to: the script has to narrow it before
/// using it, so nothing about the value is claimed that the call does not check.
const UNKNOWN: &str = "unknown";

/// Why a call to a handler whose parameter is typed `ty` (`expanded` with its aliases written
/// out) does not compile: no Rust type is checked against it, and a precise-looking annotation
/// that takes any value would be a guarantee only in appearance.
/// `browser`: the type names an element, an event or another value that is not JSON (a signal,
/// an element id, a feed URL, a message or a format), which no generated declaration stands for,
/// so the way out is a type the call checks, not a declaration.
fn unchecked(ty: &str, expanded: &str, browser: bool) -> String {
    let shown = if expanded == ty { ty.to_string() } else { format!("{ty}, which is {expanded}") };
    if browser {
        return format!("{shown}: no call can be checked against this type, so a wrong element, event or other value would compile; take one the scripts guide lists as checked: an element type, a union or a list of them (El[]), one event interface (for several events, the one they share, such as UIEvent or Event, narrowed in the script), AbortSignal, ElementId or ElementId[], FeedUrl<Row>, ScreenUrl<Data>, Holds<Row, El>, Map<string, El>, Map<El, number> (or string, or boolean), a message or a format, or a @typedef of these (a group) taken as it is, not in a list or with null; or take {UNKNOWN} and check the value in the script");
    }
    format!("{shown}: no call can be checked against this type, so a wrong argument would compile; derive ToJson on a Rust type for the value and take its declaration, import(\"../types/app\").Name, use a type the scripts guide lists as checked, or take {UNKNOWN} and check the value in the script")
}

/// Names of values a handler takes that are not JSON, besides elements and events: the browser's
/// (a node, a signal, a map of elements) and Corten's (an element id, a feed's or a screen's URL, a
/// message, a format).
const BROWSER: &[&str] = &[
    "EventTarget",
    "Node",
    "Element",
    "AbortSignal",
    "ElementId",
    "FeedUrl",
    "ScreenUrl",
    "Holds",
    "Map",
    "Window",
    "Document",
    "HTMLElementTagNameMap",
    "SVGElementTagNameMap",
    "Message",
    "NumberFormat",
    "MoneyFormat",
    "DateFormat",
    "PercentFormat",
];

/// A JSDoc block's text with each line's leading `*` taken off, so a tag written over several
/// lines reads as it would on one.
fn jsdoc_text(block: &str) -> String {
    block
        .lines()
        .map(|line| {
            let line = line.trim_start();
            if line.starts_with("*/") {
                line
            } else {
                line.strip_prefix('*').unwrap_or(line)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The names every JSDoc `@import { A, B as C } from "module"` of `module` in a block brings in,
/// as written (a tag over several lines read as one).
fn jsdoc_import(block: &str, module: &str) -> Option<Vec<String>> {
    let quoted = [format!("\"{module}\""), format!("'{module}'")];
    let block = jsdoc_text(block);
    let mut out = Vec::new();
    for (at, _) in block.match_indices("@import") {
        let Some(rest) = block[at + "@import".len()..].trim_start().strip_prefix('{') else { continue };
        let Some((names, after)) = rest.split_once('}') else { continue };
        let from = after.trim_start().strip_prefix("from").map(str::trim_start).unwrap_or("");
        if !quoted.iter().any(|q| from.starts_with(q.as_str())) {
            continue;
        }
        out.extend(names.split(',').map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|n| !n.is_empty()));
    }
    (!out.is_empty()).then_some(out)
}

/// Each name a JSDoc `@import { A, B as C } from "../types/app"` in a block brings in from the
/// declarations `corten::types` writes (a path ending in `types/app`, `.js` or `.d.ts` too), as
/// (local, declared): `("A", "A")`, `("C", "B")`.
fn jsdoc_generated_imports(block: &str) -> Vec<(String, String)> {
    let block = jsdoc_text(block);
    let mut out = Vec::new();
    for (at, _) in block.match_indices("@import") {
        let Some(rest) = block[at + "@import".len()..].trim_start().strip_prefix('{') else { continue };
        let Some((names, after)) = rest.split_once('}') else { continue };
        let Some(from) = after.trim_start().strip_prefix("from").map(str::trim_start) else { continue };
        let Some(quote) = from.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
        let Some((path, _)) = from[1..].split_once(quote) else { continue };
        if !generated_path(path) {
            continue;
        }
        for name in names.split(',').map(|n| n.split_whitespace().collect::<Vec<_>>()) {
            match name.as_slice() {
                [declared] => out.push((declared.to_string(), declared.to_string())),
                [declared, "as", local] => out.push((local.to_string(), declared.to_string())),
                _ => {}
            }
        }
    }
    out
}

/// Whether a block has a JSDoc namespace import of `module`, `@import * as name from "module"`,
/// read one `@import` at a time, each with its own `from` (a namespace import of another module
/// beside a named import of this one is not one).
fn jsdoc_namespace_import(block: &str, module: &str) -> bool {
    let quoted = [format!("\"{module}\""), format!("'{module}'")];
    let block = jsdoc_text(block);
    let starts: Vec<usize> = block.match_indices("@import").map(|(at, _)| at).collect();
    starts.iter().enumerate().any(|(n, &at)| {
        let end = starts.get(n + 1).copied().unwrap_or(block.len());
        // `* as name from "module"`, spaced as TypeScript reads it (`*as ev`, `from"m"`), after
        // a default import if there is one (`Def, * as ev`).
        let rest = block[at + "@import".len()..end].trim_start();
        let word = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
        let rest = rest[word..].trim_start().strip_prefix(',').filter(|_| word > 0).map_or(rest, str::trim_start);
        let Some(rest) = rest.strip_prefix('*').map(str::trim_start) else { return false };
        let Some(rest) = rest.strip_prefix("as").filter(|r| r.starts_with(char::is_whitespace)) else { return false };
        let rest = rest.trim_start();
        let name = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
        let Some(rest) = (name > 0).then(|| rest[name..].trim_start()).and_then(|r| r.strip_prefix("from")) else {
            return false;
        };
        quoted.iter().any(|q| rest.trim_start().starts_with(q.as_str()))
    })
}

/// The Rust bound for a JSDoc type.
fn param_type(ty: &str) -> Param {
    let ty = unwrap_parens(ty.trim());
    let element = |t: &str| dom::ELEMENTS.contains(&t);
    // `Holds<Row, HTMLTableSectionElement>` (corten/views): an element that holds Row views.
    if let Some(inner) = ty.strip_prefix("Holds<").and_then(|t| t.strip_suffix('>')) {
        let (view, el) = inner.split_once(',').map_or((inner.trim(), "HTMLElement"), |(v, e)| (v.trim(), e.trim()));
        let plain = !view.is_empty() && view.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
        return match (plain, common(el, element)) {
            (true, Some(e)) => Param::Checked(format!("ts::Holds<::corten::script::el::{e}, {}u64>", view_id(view))),
            _ => Param::Any,
        };
    }
    // `FeedUrl<Level>` (corten): the URL of a feed of `Level` rows, a route with `rows = Level`;
    // `ScreenUrl<SetListing>` (corten/read): the URL of a screen whose data is `SetListing`, a
    // route with `data = SetListing`. Each names the Rust type of that name in the component's
    // module, written plain or as the generated declaration it is (`import("../types/app").Level`).
    // Each: the prefix, the parameter it makes, and why a form it cannot read is refused.
    type Url = (&'static str, fn(String) -> Param, &'static str);
    let urls: [Url; 2] = [
        (
            "FeedUrl<",
            Param::Feed,
            "a feed's rows are one named type, FeedUrl<Level>, the Rust type Level in the component's module",
        ),
        (
            "ScreenUrl<",
            Param::Screen,
            "a screen's data is one named type, ScreenUrl<SetListing>, the Rust type SetListing in the component's module",
        ),
    ];
    for (url, named, why) in urls {
        if let Some(inner) = ty.strip_prefix(url).and_then(|t| t.strip_suffix('>')) {
            let inner = inner.trim();
            let name = match inner.strip_prefix("import(") {
                Some(rest) => rest.split_once(").").map_or("", |(_, name)| name.trim()),
                None => inner,
            };
            let plain = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            return if plain { named(name.to_string()) } else { Param::Unreadable(format!("{url}{inner}>: {why}")) };
        }
    }
    // `import("../types/app").SortBy`: a declaration `corten::types` generated from the Rust type
    // of that name.
    if let Some((import, name)) = generated_import(ty) {
        return Param::Generated { name: name.into(), import: import.into() };
    }
    if mentions_generated(ty) {
        return Param::Unreadable(format!(
            "{ty}: a generated declaration types a value alone, import(\"../types/app\").Name, so the call can be checked against its Rust type; for a list, an optional value or a generic, derive ToJson on a Rust type for the whole value and use its declaration"
        ));
    }
    // `Message<"count">` (corten): a message of the app's catalog with exactly these arguments.
    if let Some(inner) = ty.strip_prefix("Message<").and_then(|t| t.strip_suffix('>')) {
        return match message_names(inner) {
            Some(names) => Param::Checked(format!("ts::Message<{}u64>", message_id(&names))),
            None => Param::Any,
        };
    }
    if let Some(value) = ty.strip_prefix("Map<").and_then(|t| t.strip_suffix('>')).and_then(|t| t.trim().strip_prefix("string,"))
    {
        return match common(value.trim(), element) {
            Some(e) => Param::Checked(format!("ts::Map<::corten::script::el::{e}>")),
            None => Param::Any,
        };
    }
    // `Map<HTMLTableRowElement, number>`: every element of a ref with the value it gives,
    // `ref={row.with(cents)}`.
    if let Some((el, value)) = ty.strip_prefix("Map<").and_then(|t| t.strip_suffix('>')).and_then(|t| t.split_once(',')) {
        let kind = match value.trim() {
            "number" => "Number",
            "string" => "String",
            "boolean" => "Boolean",
            _ => return Param::Any,
        };
        return match common(el.trim(), element) {
            Some(e) => Param::Checked(format!("ts::Valued<::corten::script::el::{e}, ::corten::script::ts::{kind}>")),
            None => Param::Any,
        };
    }
    let item = ty.strip_suffix("[]").or_else(|| ty.strip_prefix("Array<").and_then(|t| t.strip_suffix('>')));
    if let Some(item) = item {
        let item = item.trim().trim_start_matches('(').trim_end_matches(')').trim();
        // A list of strings, from a slice, an array or a `Vec` of them.
        if item == "string" {
            return Param::Checked("ts::Array<::corten::script::ts::String>".into());
        }
        // Element ids from `#[derive(Id)]` types (`corten::script::ElementId`), never strings.
        if item == "ElementId" {
            return Param::Checked("ts::Array<::corten::script::ts::ElementId>".into());
        }
        return match common(item, element) {
            Some(e) => Param::Checked(format!("ts::Array<::corten::script::el::{e}>")),
            None => Param::Any,
        };
    }
    if let Some(e) = common(ty, element) {
        return Param::Checked(format!("el::{e}"));
    }
    if dom::EVENTS.contains(&ty) {
        return Param::Checked(format!("ev::{ty}"));
    }
    // An event interface with type arguments is that interface (`CustomEvent<{ status: number }>`
    // is a `CustomEvent`): its `detail` is the script's to type, but the event is checked.
    if let Some(interface) = generic_name(ty).filter(|name| dom::EVENTS.contains(name)) {
        return Param::Checked(format!("ev::{interface}"));
    }
    match ty {
        "AbortSignal" => Param::Checked("ts::AbortSignal".into()),
        "ElementId" => Param::Checked("ts::ElementId".into()),
        // From `corten`: the page's formats, `t.js().number()`, `.money(USD)`, `.date(..)`,
        // `.percent(2)`.
        "NumberFormat" | "MoneyFormat" | "DateFormat" | "PercentFormat" => Param::Checked(format!("ts::{ty}")),
        "string" => Param::Checked("ts::String".into()),
        "number" => Param::Checked("ts::Number".into()),
        "boolean" => Param::Checked("ts::Boolean".into()),
        _ => Param::Any,
    }
}

/// What a `Message<"a" | "b">` parameter and a message with the arguments `a` and `b` are both
/// checked by: FNV-1a of the names, sorted and joined by commas.
pub(crate) fn message_id(names: &[&str]) -> u64 {
    let mut names = names.to_vec();
    names.sort_unstable();
    names.dedup();
    view_id(&names.join(","))
}

/// The argument names of `"a" | "b"`, or `None` when it is not a union of string literals.
fn message_names(union: &str) -> Option<Vec<&str>> {
    union
        .split('|')
        .map(|part| {
            let part = part.trim();
            let name = part.strip_prefix('"').and_then(|p| p.strip_suffix('"'))?;
            (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
        })
        .collect()
}

/// `corten::script::view_id`: FNV-1a of a view's name.
pub(crate) fn view_id(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, b| (hash ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// One element interface, or for a union of them the closest one they all are.
fn common(ty: &str, element: impl Fn(&str) -> bool) -> Option<String> {
    let parts: Vec<&str> = ty.split('|').map(str::trim).collect();
    if !parts.iter().all(|p| element(p)) {
        return None;
    }
    if parts.len() == 1 {
        return Some(parts[0].to_string());
    }
    Some(if parts.iter().all(|p| p.starts_with("HTML")) { "HTMLElement" } else { "Element" }.to_string())
}

/// `script!(pub mod validity = "shared/validity.js");`: a handler module shared by components,
/// with a `COMPONENT` the app lists once.
pub fn expand(input: TokenStream) -> Result<TokenStream, Error> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let mut i = 0;
    let mut vis = TokenStream::new();
    if is_ident(tokens.first(), "pub") {
        vis.extend([tokens[0].clone()]);
        i = 1;
        if let Some(TokenTree::Group(g)) = tokens.get(1) {
            if g.delimiter() == Delimiter::Parenthesis {
                vis.extend([tokens[1].clone()]);
                i = 2;
            }
        }
    }
    let usage = "script!(pub mod validity = \"validity.js\");: a module name and the script's path, from this file's directory";
    let (Some(TokenTree::Ident(kw)), Some(TokenTree::Ident(name)), true, Some(TokenTree::Literal(path))) =
        (tokens.get(i), tokens.get(i + 1), is_punct(tokens.get(i + 2), '='), tokens.get(i + 3))
    else {
        return err(tokens.first().map_or(Span::call_site(), TokenTree::span), usage);
    };
    if kw.to_string() != "mod" {
        return err(kw.span(), usage);
    }
    let file = crate::tokens::string_value(path).ok_or((path.span(), usage.to_string()))?;
    let located = crate::style::locate(&file, path.span())?;
    let module = Module::read(&located, path.span())?;
    if module.keeps {
        return err(
            path.span(),
            format!(
                "{}: keep() is the state of the component whose handler runs, and a script! module is shared by \
                 components: keep the state in each component's own script (#[component(js)]) or in the DOM",
                module.file
            ),
        );
    }
    let mut items = q(
        "#[doc = \" The module, for `App::components`.\"] pub const COMPONENT: ::corten::Component = ::corten::Component {
            name: __A0, script: ::core::option::Option::Some(__A1), style: ::core::option::Option::None, event: ::core::option::Option::None,
            view: ::core::option::Option::None, anchor: __A2,
        };",
        &[literal(&module.name), module.literal("super::"), crate::id::anchor(&name.to_string())],
    );
    // Served at `scripts/{name}.js`, as a component's script is: two with one name fail to build.
    items.extend(crate::id::guards(&name.to_string(), &[("two_scripts_are", &module.name, true)]));
    Ok(module.module(vis, name.clone(), q("::core::option::Option::Some(&COMPONENT)", &[]), None, Some(items)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::linear;

    #[test]
    fn an_event_with_type_arguments_is_its_interface_only_when_it_is_the_whole_type() {
        let event = |e: &str| Param::Checked(format!("ev::{e}"));
        assert_eq!(param_type("CustomEvent<{ status: number }>"), event("CustomEvent"));
        assert_eq!(param_type("CustomEvent<{ run: () => void }>"), event("CustomEvent"));
        assert_eq!(param_type("CustomEvent<Map<string, number>>"), event("CustomEvent"));
        assert_eq!(param_type("(CustomEvent<{ a: number }>)"), event("CustomEvent"));
        // A union or an index that starts with one is another type, as it was before.
        assert_eq!(param_type("CustomEvent<{ a: number }> | KeyboardEvent"), Param::Any);
        assert_eq!(param_type("KeyboardEvent | CustomEvent<{ a: number }>"), Param::Any);
        assert_eq!(param_type("CustomEvent<{ a: number }> | string"), Param::Any);
        assert_eq!(param_type("CustomEvent<{ a: number }> | AbortSignal"), Param::Any);
        assert_eq!(param_type("CustomEvent<{ status: number }>[\"detail\"]"), Param::Any);
        assert_eq!(param_type("NotAnEvent<{ a: number }>"), Param::Any);
        // A bracket in a quoted string is text.
        assert_eq!(param_type("CustomEvent<{ op: \">\" }>"), event("CustomEvent"));
        assert_eq!(param_type("CustomEvent<{ s: `a>b` }>"), event("CustomEvent"));
        assert_eq!(param_type("CustomEvent<{ a: \"<\" }> | Foo<\">\">"), Param::Any);
    }

    #[test]
    fn a_map_from_elements_to_numbers_text_or_bools_takes_a_ref_with_values() {
        let valued =
            |e: &str, k: &str| Param::Checked(format!("ts::Valued<::corten::script::el::{e}, ::corten::script::ts::{k}>"));
        assert_eq!(param_type("Map<HTMLTableRowElement, number>"), valued("HTMLTableRowElement", "Number"));
        assert_eq!(param_type("Map<HTMLElement,string>"), valued("HTMLElement", "String"));
        assert_eq!(param_type("Map<HTMLLIElement, boolean>"), valued("HTMLLIElement", "Boolean"));
        // Keys are still text: elements by their key.
        assert_eq!(
            param_type("Map<string, HTMLTableCellElement>"),
            Param::Checked("ts::Map<::corten::script::el::HTMLTableCellElement>".into())
        );
        // A value no ref gives, or a key that is not an element, is not checked against anything.
        for ty in
            ["Map<HTMLTableRowElement, Date>", "Map<HTMLTableRowElement, number[]>", "Map<string, number>", "Map<Node, number>"]
        {
            assert_eq!(param_type(ty), Param::Any, "{ty}");
        }
    }

    #[test]
    fn a_script_that_imports_keep_keeps_state() {
        assert_eq!(keeps("import { keep } from \"corten\";"), Ok(true));
        assert_eq!(keeps("import { subscribe, keep as k } from 'corten';"), Ok(true));
        assert_eq!(keeps("import {\n  subscribe,\n  keep,\n} from \"corten\";"), Ok(true));
        assert_eq!(keeps("import { subscribe } from \"corten\";\n/** @import { Message } from \"corten\" */"), Ok(false));
        assert_eq!(keeps("import { keep } from \"./keep.js\";"), Ok(false));
        assert_eq!(keeps("import { Row } from \"corten/views\";"), Ok(false));
        assert_eq!(keeps("import { keep } from \"corten\"; // state per instance"), Ok(true));
        assert_eq!(keeps("import {keep} from\"corten\""), Ok(true));
        assert_eq!(keeps("import {\n  fromCents,\n  keep\n} from \"corten\";"), Ok(true));
        assert_eq!(keeps("/** @typedef {import(\"corten\").Message} M */\n// import(\"corten\")"), Ok(false));
        assert_eq!(keeps("const m = /** @type {import(\"corten\").Message<\"count\">} */ (x);"), Ok(false));
        assert_eq!(keeps("/* eslint-disable */ import { keep } from \"corten\";"), Ok(true));
        assert_eq!(keeps("/**\n * @param {import(\"corten\").Message} m\n */"), Ok(false));
        assert_eq!(from_corten("import { subscribe, keep as k } from 'corten';"), Ok(vec!["subscribe".into(), "keep".into()]));
        assert_eq!(
            from_corten("import { keep } from \"corten\";\nimport {\n  ready,\n  keep,\n} from \"corten\";"),
            Ok(vec!["keep".into(), "ready".into()])
        );
        assert_eq!(from_corten("import { Row } from \"corten/views\";\n/** @import { Message } from \"corten\" */"), Ok(vec![]));
        assert!(keeps("import * as corten from \"corten\";").unwrap_err().1.contains("by name"));
        assert!(keeps("const { keep } = await import(\"corten\");").unwrap_err().1.contains("by name"));
    }

    #[test]
    fn exports_and_jsdoc_types_become_handlers() {
        let source = r#"// @ts-check
import { keep } from "corten";

/**
 * Moves the rest into the table.
 * @param {HTMLTableSectionElement} rows
 * @param {HTMLTemplateElement} rest
 * @param {MouseEvent} event
 */
export function showAll(rows, rest, event) {}

/** @param {HTMLTableCellElement[]} cells @param {unknown} stock @param {AbortSignal} signal @param {string} url */
export async function watch(cells, stock, signal, url) {}

function helper() {}
"#;
        let (handlers, groups) = parse(source).unwrap();
        assert!(groups.is_empty());
        assert_eq!(handlers.len(), 2);
        assert_eq!(handlers[0].name, "showAll");
        assert_eq!(handlers[0].doc, "Moves the rest into the table.");
        let kinds: Vec<String> = handlers
            .iter()
            .flat_map(|h| h.params.iter())
            .map(|(n, p)| match p {
                Param::Checked(t) => format!("{n}:{t}"),
                other => format!("{n}:{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "rows:el::HTMLTableSectionElement",
                "rest:el::HTMLTemplateElement",
                "event:ev::MouseEvent",
                "cells:ts::Array<::corten::script::el::HTMLTableCellElement>",
                "stock:Any",
                "signal:ts::AbortSignal",
                "url:ts::String",
            ]
        );
    }

    #[test]
    fn a_type_no_call_is_checked_against_refuses_the_call_and_unknown_takes_any_value() {
        // #1037: each of these took any JSON value from Rust while the annotation looked precise.
        for ty in [
            "{ count: number }",
            "Level",
            "Level | null",
            "number[]",
            "boolean[]",
            "string | null",
            "number=",
            "object",
            "Record<string, number>",
            "[string, number]",
            "Json",
            "any",
            "*",
            "MouseEvent | KeyboardEvent",
        ] {
            let source = format!(
                "/** @typedef {{{{ id: string, qty: number }}}} Level */\n/** @typedef {{string | number | Json[]}} Json */\n/** @param {{{ty}}} a */\nexport function f(a) {{}}"
            );
            let why = refusal(&source);
            assert!(why.starts_with("f: a: ") && why.contains("no call can be checked against this type"), "{ty}: {why}");
        }
        // An element or an event no call is checked against is pointed at one that is, not at JSON.
        for ty in ["MouseEvent | KeyboardEvent", "HTMLElement | null", "EventTarget", "Saved | Cleared", "Map<string, Foo>"] {
            let source = format!(
                "import {{ Saved, Cleared }} from \"corten/events\";\n/** @param {{{ty}}} a */\nexport function f(a) {{}}"
            );
            let why = refusal(&source);
            assert!(why.contains("UIEvent or Event") && !why.contains("ToJson"), "{ty}: {why}");
        }
        assert!(!refusal("/** @param {{ n: number }} a */\nexport function f(a) {}").contains("UIEvent"));
        // A group, a message or a format in another shape is not JSON either.
        for ty in ["Parts | null", "Parts[]", "Message<\"n\"> | null", "NumberFormat | null", "HTMLElementTagNameMap[\"dialog\"]"]
        {
            let source = format!(
                "/** @typedef {{{{ box: HTMLInputElement }}}} Parts */\n/** @param {{{ty}}} a */\nexport function f(a) {{}}"
            );
            let why = refusal(&source);
            assert!(why.contains("a group") && !why.contains("ToJson"), "{ty}: {why}");
        }
        // A JSON type of the script's own named as a DOM interface is JSON.
        let why =
            refusal("/** @typedef {{ id: string, children: Node[] }} Node */\n/** @param {Node} a */\nexport function f(a) {}");
        assert!(why.contains("ToJson") && !why.contains("UIEvent"), "{why}");
        // A typedef is named as it was written, with what it stands for.
        let why = refusal("/** @typedef {{ id: string }} Level */\n/** @param {Level} a */\nexport function f(a) {}");
        assert!(why.starts_with("f: a: Level: no call"), "{why}");
        let why = refusal("/** @typedef {number[]} Ids */\n/** @param {Ids} a */\nexport function f(a) {}");
        assert!(why.starts_with("f: a: Ids, which is number[]: no call"), "{why}");
        // `unknown` claims nothing the call does not check: the script narrows it.
        let (handlers, _) =
            parse("/** @typedef {unknown} Raw */\n/** @param {unknown} a @param {Raw} b */\nexport function f(a, b) {}").unwrap();
        assert_eq!(handlers[0].params, [("a".to_string(), Param::Any), ("b".to_string(), Param::Any)]);
        // A group with a field of such a type refuses a handler that takes it, and one that only
        // the script keeps is the script's to type.
        let group = "/** @typedef {{ box: HTMLInputElement, words: string[][] }} Parts */\n";
        let why = refusal(&format!("{group}/** @param {{Parts}} p */\nexport function f(p) {{}}"));
        assert!(why.starts_with("f: p: Parts: words: string[][]: no call can be checked"), "{why}");
        let (handlers, groups) =
            parse(&format!("{group}/** @param {{HTMLInputElement}} b */\nexport function f(b) {{}}")).unwrap();
        assert_eq!((groups.len(), &handlers[0].params[0].1), (1, &Param::Checked("el::HTMLInputElement".into())));
        let (handlers, _) = parse(
            "/** @typedef {{ box: HTMLInputElement, raw: unknown }} Parts */\n/** @param {Parts} p */\nexport function f(p) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Group("Parts".into()));
    }

    #[test]
    fn an_event_imported_in_jsdoc_is_its_rust_type() {
        let source = "/** @import { Saved, Cleared as Done } from \"corten/events\" */\n/** @import { Message } from \"corten\" */\n/** @param {Saved} a @param {Done} b */\nexport function f(a, b) {}";
        let (handlers, _) = parse(source).unwrap();
        assert_eq!(
            handlers[0].params,
            [("a".to_string(), Param::Event("Saved".into())), ("b".to_string(), Param::Event("Cleared".into()))]
        );
        // Not served with the script, which imports nothing when it runs.
        let (_, _, imports, _) = parse_all(source).unwrap();
        assert!(imports.is_empty(), "{imports:?}");
        // Several imports in one block, and a list over several lines.
        let source = "/**\n * @import { Message } from \"corten\"\n * @import { Saved } from 'corten/events'\n * @import {\n *   Cleared,\n *   RowToggled as Toggled,\n * } from \"corten/events\"\n */\n/** @param {Saved} a @param {Cleared} b @param {Toggled} c */\nexport function f(a, b, c) {}";
        let (handlers, _) = parse(source).unwrap();
        let params: Vec<&Param> = handlers[0].params.iter().map(|(_, p)| p).collect();
        assert_eq!(params, [&Param::Event("Saved".into()), &Param::Event("Cleared".into()), &Param::Event("RowToggled".into())]);
        // `from` on the line after the list.
        let (handlers, _) =
            parse("/**\n * @import { Saved }\n * from \"corten/events\"\n */\n/** @param {Saved} a */\nexport function f(a) {}")
                .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Event("Saved".into()));
        // A namespace import is refused, as an import statement's is.
        let err = parse("/** @import * as ev from \"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}")
            .unwrap_err();
        assert!(err.1.starts_with("import typed events by name"), "{err:?}");
        // With any spacing, and `from` on the next line.
        for source in [
            "/** @import\t*\tas ev from \"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/** @import  *  as  ev  from  'corten/events' */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/**\n * @import * as ev\n * from \"corten/events\"\n */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
        ] {
            let err = parse(source).unwrap_err();
            assert!(err.1.starts_with("import typed events by name"), "{source}: {err:?}");
        }
        // Over several lines, and with an alias that holds `from`.
        for source in [
            "/**\n * @import\n * * as ev from \"corten/events\"\n */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/**\n * @import *\n * as ev from \"corten/events\"\n */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/** @import * as fromEvents from \"corten/events\" */\n/** @param {fromEvents.Saved} a */\nexport function f(a) {}",
        ] {
            let err = parse(source).unwrap_err();
            assert!(err.1.starts_with("import typed events by name"), "{source}: {err:?}");
        }
        // With no space where TypeScript needs none, and after a default import.
        for source in [
            "/** @import *as ev from \"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/** @import * as ev from\"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/** @import Def, * as ev from \"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
            "/** @import Def,* as ev from \"corten/events\" */\n/** @param {ev.Saved} a */\nexport function f(a) {}",
        ] {
            let err = parse(source).unwrap_err();
            assert!(err.1.starts_with("import typed events by name"), "{source}: {err:?}");
        }
        // A named import with its list or its module on the next line.
        for source in [
            "/**\n * @import\n * { Saved } from \"corten/events\"\n */\n/** @param {Saved} a */\nexport function f(a) {}",
            "/**\n * @import { Saved } from\n * \"corten/events\"\n */\n/** @param {Saved} a */\nexport function f(a) {}",
        ] {
            let (handlers, _) = parse(source).unwrap();
            assert_eq!(handlers[0].params[0].1, Param::Event("Saved".into()), "{source}");
        }
        // `A as B` spaced with tabs, two spaces, or over a line break.
        let (handlers, _) = parse("/**\n * @import { Saved  as\tDone,\n *   RowToggled\n *   as Toggled } from \"corten/events\"\n */\n/** @param {Done} a @param {Toggled} b */\nexport function f(a, b) {}").unwrap();
        let params: Vec<&Param> = handlers[0].params.iter().map(|(_, p)| p).collect();
        assert_eq!(params, [&Param::Event("Saved".into()), &Param::Event("RowToggled".into())]);
        // Only that module: one whose name starts with it, a named import, or a malformed tag is not one.
        for block in [
            "/** @import * as ev from \"corten/events-extra\" */",
            "/** @import * as ev from \"corten/events/x\" */",
            "/** @import { Saved } from \"corten/events\" */",
            "/** @import * */",
            "/** @import * as */",
            "/** @import * as ev from \"corten/events */",
            "/** @import , * as ev from \"corten/events\" */",
            "/** @import * as \u{e9} */",
            "/** @import",
        ] {
            assert!(!jsdoc_namespace_import(block, "corten/events"), "{block}");
        }
        // A namespace import of another module beside a named import of typed events is not one.
        let (handlers, _) = parse("/**\n * @import * as app from \"../types/app\"\n * @import { Saved } from \"corten/events\"\n */\n/** @param {Saved} a */\nexport function f(a) {}")
            .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Event("Saved".into()));
    }

    /// A parameter whose type no call is checked against: a call to its handler does not compile.
    fn unchecked_call(param: &Param) -> bool {
        matches!(param, Param::Refused(why) if why.contains("no call can be checked against this type"))
    }

    /// Why a call to the script's handler does not compile: its first refused parameter's reason,
    /// or the script's own error.
    fn refusal(source: &str) -> String {
        match parse(source) {
            Err((_, why)) => why,
            Ok((handlers, _)) => handlers
                .iter()
                .flat_map(|h| &h.params)
                .find_map(|(_, p)| if let Param::Refused(why) = p { Some(why.clone()) } else { None })
                .unwrap_or_else(|| panic!("nothing refused: {handlers:?}")),
        }
    }

    #[test]
    fn an_element_id_or_a_feed_url_in_another_shape_gets_the_advice_that_names_them() {
        for ty in ["ElementId | null", "FeedUrl<Level> | null"] {
            let why = refusal(&format!("/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
            assert!(why.contains("a wrong element, event or other value would compile"), "{ty}: {why}");
            assert!(why.contains("ElementId or ElementId[], FeedUrl<Row>"), "{ty}: {why}");
        }
    }

    #[test]
    fn a_group_field_typed_by_a_group_gets_the_same_advice_in_either_order() {
        let outer = "/** @typedef {{ button: HTMLButtonElement; inner: Inner | null }} Outer */\n";
        let inner = "/** @typedef {{ input: HTMLInputElement }} Inner */\n";
        let handler = "/** @param {Outer} a */\nexport function f(a) {}";
        for source in [format!("{outer}{inner}{handler}"), format!("{inner}{outer}{handler}")] {
            let why = refusal(&source);
            assert!(why.contains("a wrong element, event or other value would compile"), "{source}: {why}");
        }
    }

    #[test]
    fn a_feed_url_names_its_rows_by_the_rust_type_or_does_not_compile() {
        let (handlers, _) = parse(
            "/** @typedef {import(\"../types/app\").Level} Level */\n/** @param {FeedUrl<Level>} a @param {FeedUrl<import(\"../types/app\").Level>} b */\nexport function f(a, b) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Feed("Level".into()));
        assert_eq!(handlers[0].params[1].1, Param::Feed("Level".into()), "the generated declaration, imported where it is used");
        for ty in ["FeedUrl<Level[]>", "FeedUrl<Level | Stock>", "FeedUrl<>"] {
            let err = (0, refusal(&format!("/** @param {{{ty}}} a */\nexport function f(a) {{}}")));
            assert!(err.1.contains("one named type"), "{ty}: {}", err.1);
        }
    }

    #[test]
    fn a_feed_url_refuses_a_row_not_from_the_generated_declarations() {
        for source in [
            "/** @typedef {{ id: string, invented: boolean }} Level */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @typedef {import(\"./level.js\").Level} Level */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @import { Level } from \"./level.js\" */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @import { Level } from \"../mytypes/app\" */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @import { Stock } from \"../types/app\" */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
            "/** @param {FeedUrl<import(\"./level.js\").Level>} a */\nexport function f(a) {}",
            "/** @typedef {{ id: string }} Level */\n/** @typedef {{ feed: FeedUrl<Level> }} Following */\n/** @param {Following} a */\nexport function f(a) {}",
        ] {
            let why = refusal(source);
            assert!(why.contains("the declaration corten::types writes for the route's rows"), "{source}: {why}");
        }
    }

    #[test]
    fn a_feed_url_resolves_generated_imports_and_aliases_to_the_rust_type() {
        let (handlers, _) = parse(
            "/** @import { Level, Stock as Price } from \"../types/app\" */\n/** @import { Slot } from '../../types/app.js' */\n/** @typedef {Price} Row */\n/** @typedef {Row} Shown */\n/** @typedef {FeedUrl<Shown>} Feed */\n/** @param {FeedUrl<Level>} a @param {FeedUrl<Price>} b @param {FeedUrl<Slot>} c @param {FeedUrl<Shown>} d @param {Feed} e */\nexport function f(a, b, c, d, e) {}",
        )
        .unwrap();
        for (n, name) in ["Level", "Stock", "Slot", "Stock", "Stock"].into_iter().enumerate() {
            assert_eq!(handlers[0].params[n].1, Param::Feed(name.into()), "parameter {n}");
        }
    }

    #[test]
    fn a_feed_url_or_screen_url_in_parentheses_still_requires_a_generated_declaration() {
        for url in ["FeedUrl", "ScreenUrl"] {
            let source = format!(
                "/** @typedef {{{{ id: string }}}} Data */\n/** @param {{({url}<Data>)}} a */\nexport function f(a) {{}}",
            );
            let why = refusal(&source);
            assert!(why.contains("the declaration corten::types writes"), "{source}: {why}");
            let source = format!(
                "/** @typedef {{import(\"../types/app\").Data}} Data */\n/** @param {{({url}<Data>)}} a */\nexport function f(a) {{}}",
            );
            let (handlers, _) = parse(&source).unwrap();
            let expected = if url == "FeedUrl" { Param::Feed("Data".into()) } else { Param::Screen("Data".into()) };
            assert_eq!(handlers[0].params[0].1, expected);
        }
    }

    #[test]
    fn a_screen_url_names_its_data_by_the_rust_type_or_does_not_compile() {
        let (handlers, _) = parse(
            "/** @typedef {import(\"../types/app\").Listing} Listing */\n/** @param {ScreenUrl<Listing>} a @param {ScreenUrl<import(\"../types/app\").Listing>} b */\nexport function f(a, b) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Screen("Listing".into()), "a screen of an alias");
        assert_eq!(
            handlers[0].params[1].1,
            Param::Screen("Listing".into()),
            "the generated declaration, imported where it is used"
        );
        let (handlers, _) = parse(
            "/** @typedef {import(\"../types/app\").Listing} Data */\n/** @param {ScreenUrl<Data>} a */\nexport function f(a) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Screen("Listing".into()), "the Rust type an alias names");
        // Imported by name from the declarations, at any depth, renamed or through a typedef.
        let (handlers, _) = parse(
            "/**\n * @import { Listing, Order as Bought } from \"../types/app\"\n * @import { Step } from '../../types/app.js'\n */\n/** @typedef {Bought} Shown */\n/** @param {ScreenUrl<Listing>} a @param {ScreenUrl<Bought>} b @param {ScreenUrl<Step>} c @param {ScreenUrl<Shown>} d */\nexport function f(a, b, c, d) {}",
        )
        .unwrap();
        for (n, name) in ["Listing", "Order", "Step", "Order"].into_iter().enumerate() {
            assert_eq!(handlers[0].params[n].1, Param::Screen(name.into()), "parameter {n}");
        }
        for ty in ["ScreenUrl<Listing[]>", "ScreenUrl<Listing | null>", "ScreenUrl<>"] {
            let why = refusal(&format!("/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
            assert!(why.contains("a screen's data is one named type"), "{ty}: {why}");
        }
        // A name that is not the generated declaration matches the Rust type by its name alone,
        // whatever its shape: a type of the script's own, or one never declared.
        for source in [
            "/** @typedef {{ name: string }} Listing */\n/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
            "/** @typedef {import(\"./listing.js\").Listing} Listing */\n/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
            "/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
            "/** @import { Listing } from \"./listing.js\" */\n/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
            "/** @import { Listing } from \"../mytypes/app\" */\n/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
            "/** @import { Order } from \"../types/app\" */\n/** @param {ScreenUrl<Listing>} a */\nexport function f(a) {}",
        ] {
            let why = refusal(source);
            assert!(why.contains("the declaration corten::types writes for the route's data"), "{source}: {why}");
        }
        // In another shape (with null, in a list) it is a browser value no call is checked against.
        let why = refusal("/** @param {ScreenUrl<Listing> | null} a */\nexport function f(a) {}");
        assert!(why.contains("FeedUrl<Row>, ScreenUrl<Data>"), "{why}");
    }

    #[test]
    fn a_generated_type_is_the_rust_type_and_a_literal_union_does_not_compile() {
        let (handlers, _) = parse(
            "/** @typedef {import(\"../types/app\").SortBy} SortBy */\n/** @param {SortBy} a @param {import(\"../../types/app.js\").Step} b @param {import(\"./other\").Thing} c @param {import(\"../types/app.d.ts\").Ready} d */\nexport function f(a, b, c, d) {}",
        )
        .unwrap();
        assert_eq!(
            handlers[0].params[0].1,
            Param::Generated { name: "SortBy".into(), import: "../types/app".into() },
            "through a typedef"
        );
        assert_eq!(
            handlers[0].params[1].1,
            Param::Generated { name: "Step".into(), import: "../../types/app.js".into() },
            "written in place"
        );
        assert!(unchecked_call(&handlers[0].params[2].1), "not the generated declarations");
        assert_eq!(handlers[0].params[3].1, Param::Generated { name: "Ready".into(), import: "../types/app.d.ts".into() });
        for (source, what) in [
            ("/** @param {\"name\" | \"price\"} by */\nexport function f(by) {}", "a union"),
            ("/** @param {'grid'} by */\nexport function f(by) {}", "one literal"),
            ("/** @typedef {\"a\" | \"b\"} Mode */\n/** @param {Mode} by */\nexport function f(by) {}", "a typedef of one"),
            ("/** @param {\"a\" | \"b\" | null} by */\nexport function f(by) {}", "with null"),
            ("/** @param {\"a\" | \"b\"=} by */\nexport function f(by) {}", "optional"),
            ("/** @param {\"a|b\"} by */\nexport function f(by) {}", "a literal with a bar"),
            ("/** @typedef {\"a\" | \"b\"} Mode */\n/** @typedef {Mode} Shown */\n/** @param {Shown} by */\nexport function f(by) {}", "a typedef of a typedef"),
            ("/** @typedef {{ el: HTMLElement, mode: \"a\" | \"b\" }} Sel */\n/** @param {Sel} s */\nexport function f(s) {}", "a group's field"),
        ] {
            let err = (0, refusal(source));
            assert!(err.1.contains("is a Rust enum the markup passes"), "{what}: {}", err.1);
        }
        let (deep, _) = parse(
            "/** @typedef {import(\"../types/app\").Tab} Tab */\n/** @typedef {Tab} Shown */\n/** @param {Shown} a @param {import(\"./mytypes/app\").Tab} b */\nexport function f(a, b) {}",
        )
        .unwrap();
        assert_eq!(
            deep[0].params[0].1,
            Param::Generated { name: "Tab".into(), import: "../types/app".into() },
            "through a typedef of a typedef"
        );
        assert!(unchecked_call(&deep[0].params[1].1), "types/app as whole segments only");
        for ty in [
            "import(\"../types/app\").Tab | null",
            "import(\"../types/app\").Tab[]",
            "import(\"../types/app\").Tab=",
            "import(\"../types/app\").Page<Row>",
        ] {
            let err = (0, refusal(&format!("/** @param {{{ty}}} a */\nexport function f(a) {{}}")));
            assert!(err.1.contains("types a value alone"), "{ty}: {}", err.1);
        }
        for alias in ["Tab[]", "Tab | null", "Tab=", "Array<Tab>", "?Tab"] {
            let source = format!(
                "/** @typedef {{import(\"../types/app\").Tab}} Tab */\n/** @param {{{alias}}} a */\nexport function f(a) {{}}"
            );
            assert!(refusal(&source).contains("types a value alone"), "{alias}");
        }
        let (feed, _) = parse(
            "/** @typedef {import(\"../types/app\").Level} Level */\n/** @param {FeedUrl<Level>} a */\nexport function f(a) {}",
        )
        .unwrap();
        assert_eq!(feed[0].params[0].1, Param::Feed("Level".into()), "a feed of an alias");
        // A script's own types of plain values are its own, whatever they hold.
        for typedef in [
            "/** @typedef {{ id: string, mode: \"a\" | \"b\" }} State */",
            "/** @typedef {object} Saved\n * @property {\"a\" | \"b\"} mode */",
            "/** @typedef {{ id: string, rows: import(\"./types/app\").Tab[] }} Payload */",
        ] {
            parse(&format!("{typedef}\n/** @param {{HTMLElement}} el */\nexport function f(el) {{}}")).unwrap();
        }
        let grouped = "/** @typedef {import(\"../types/app\").Tab} Tab */\n/** @typedef {{ el: HTMLElement, tabs: Tab[] }} Sel */\n/** @param {Sel} s */\nexport function f(s) {}";
        assert!(refusal(grouped).contains("types a value alone"), "a group's field");
        // A group no handler takes is the script's own, whatever it holds.
        let own = "/** @typedef {import(\"../types/app\").Tab} Tab */\n/** @typedef {{ el: HTMLElement, tabs: Tab[], tab: Tab | null }} Kept */\n/** @param {HTMLElement} el */\nexport function f(el) {}";
        parse(own).unwrap();
        // A typedef of a compound type is checked as the type it names.
        for (typedef, what) in [
            ("import(\"../types/app\").Tab | null", "types a value alone"),
            ("import(\"../types/app\").Tab[]", "types a value alone"),
            ("\"a\" | \"b\" | null", "is a Rust enum the markup passes"),
        ] {
            let source = format!("/** @typedef {{{typedef}}} Shown */\n/** @param {{Shown}} a */\nexport function f(a) {{}}");
            assert!(refusal(&source).contains(what), "{typedef}");
        }
        // A list or a generic of a set of names is refused as the set is.
        for ty in ["(\"a\" | \"b\")[]", "Array<\"a\" | \"b\">", "Readonly<Mode>", "Record<Mode, number>"] {
            let source = format!("/** @typedef {{\"a\" | \"b\"}} Mode */\n/** @param {{{ty}}} a */\nexport function f(a) {{}}");
            assert!(refusal(&source).contains("is a Rust enum the markup passes"), "{ty}");
        }
        // However a set of names is wrapped.
        for ty in [
            "Mode[]=",
            "Mode[] | null",
            "Array<Mode> | null",
            "(\"a\"|\"b\")[]=",
            "[Mode, number]",
            "{ m: Mode }",
            "Readonly<Modes>",
        ] {
            let source = format!(
                "/** @typedef {{\"a\" | \"b\"}} Mode */\n/** @typedef {{Mode[]}} Modes */\n/** @param {{{ty}}} a */\nexport function f(a) {{}}"
            );
            assert!(refusal(&source).contains("is a Rust enum the markup passes"), "{ty}");
        }
        // A generated declaration through two typedefs, or in a typedef of plain values, is refused
        // as it is written in place.
        for (typedefs, ty) in [
            ("/** @typedef {Tab[]} Tabs */", "Tabs | null"),
            ("/** @typedef {Tab[]} Tabs */", "Readonly<Tabs>"),
            ("/** @typedef {Tab[]} Tabs */\n/** @typedef {Tabs | null} MaybeTabs */", "MaybeTabs"),
            ("/** @typedef {{ id: string, tab: Tab }} Picked */", "Picked"),
        ] {
            let source = format!(
                "/** @typedef {{import(\"../types/app\").Tab}} Tab */\n{typedefs}\n/** @param {{{ty}}} a */\nexport function f(a) {{}}"
            );
            let err = refusal(&source);
            assert!(err.contains("types a value alone") || err.contains("shape the call is not checked against"), "{ty}: {err}");
        }
        // A generic typedef of the script's own (`@template`) is a definition, not a name for
        // another type, so `Holds` declared in the script keeps its check.
        let generic = "/**\n * @template Row, El\n * @typedef {El & { readonly \"corten.holds\": Row }} Holds\n */\n/** @param {Holds<Row, HTMLTableSectionElement>} body */\nexport function f(body) {}";
        let (held, _) = parse(generic).unwrap();
        assert!(matches!(&held[0].params[0].1, Param::Checked(p) if p.starts_with("ts::Holds")), "{:?}", held[0].params[0].1);
        let mode = "/** @typedef {\"a\" | \"b\"} Mode */\n/** @param {Mode | null} m */\nexport function f(m) {}";
        assert!(refusal(mode).contains("is a Rust enum the markup passes"), "an alias of a set, or null");
        let (fine, _) = parse("/** @typedef {\"a\" | \"b\"} Mode */\n/** @param {string} s */\nexport function f(s) {}").unwrap();
        assert_eq!(fine[0].params[0].1, Param::Checked("ts::String".into()), "a typedef no handler takes is the script's");
        // A script's own state with an element in it is a group only when a handler takes it.
        let kept = "/** @typedef {{ from: \"a\" | \"b\", back: HTMLButtonElement }} Moving */\n/** @param {HTMLElement} el */\nexport function f(el) {}";
        parse(kept).unwrap();
        let taken = format!("{kept}\n/** @param {{Moving}} m */\nexport function g(m) {{}}");
        assert!(refusal(&taken).contains("Moving: from"), "a group a handler takes");
    }

    #[test]
    fn aliases_are_written_out_once_however_they_refer_to_each_other() {
        // A recursive JSON type beside many aliases, and a long chain: each alias is written out
        // once, so the time grows with the script, not with the ways aliases nest.
        let mut source =
            String::from("/** @typedef {string | number | boolean | null | Json[] | { [key: string]: Json }} Json */\n");
        for i in 0..40 {
            source += &format!("/** @typedef {{string}} S{i} */\n");
        }
        linear("aliases beside a recursive type, and a chain", 400, |n| {
            let mut source = source.clone();
            for i in 0..n {
                source += &format!("/** @typedef {{A{} | null}} A{i} */\n", i + 1);
            }
            source += "/** @typedef {{ id: string, data: Json }} Saved */\n/** @param {Json} a @param {Saved} b @param {A0} c */\nexport function f(a, b, c) {}";
            let (handlers, _) = parse(&source).unwrap();
            assert!(handlers[0].params.iter().all(|(_, p)| unchecked_call(p)), "{:?}", handlers[0].params);
        });
    }

    #[test]
    fn keys_and_indexed_types_are_not_names_and_a_typedef_holding_a_declaration_is_refused_in_any_shape() {
        let fine = r#"/** @typedef {import("../types/app").Tab} Tab */
/** @param {{ "aria-label": string }} a @param {HTMLElementTagNameMap["dialog"]} b @param {{ Tab: string }} c @param {`item-${string}`} d @param {(Tab: number) => void} e */
export function f(a, b, c, d, e) {}"#;
        let (handlers, _) = parse(fine).unwrap();
        assert!(handlers[0].params.iter().all(|(_, p)| unchecked_call(p)), "{:?}", handlers[0].params);
        let plain = "/** @typedef {import(\"../types/app\").Tab} Tab */\n/** @typedef {{ id: string, tab: Tab }} P */\n/** @typedef {{ inner: P }} Outer */\n";
        for ty in ["P", "P=", "P | null", "P[]", "Outer", "Outer | null"] {
            let source = format!("{plain}/** @param {{{ty}}} a */\nexport function f(a) {{}}");
            let why = refusal(&source);
            assert!(why.contains("generated declaration"), "{ty}: {why}");
        }
        let modes = "/** @typedef {{ id: string, m: \"x\" | \"y\" }} P */\n/** @param {P | null} a */\nexport function f(a) {}";
        assert!(refusal(modes).contains("one of several names"));
        // A view's name, written through a typedef, is still that name.
        let rows = "/** @typedef {import(\"../types/app\").OrderRow} OrderRow */\n/** @param {Holds<OrderRow, HTMLTableSectionElement>} a */\nexport function f(a) {}";
        let (handlers, _) = parse(rows).unwrap();
        assert!(matches!(&handlers[0].params[0].1, Param::Checked(t) if t.starts_with("ts::Holds<")), "{:?}", handlers[0].params);
        // An error names the type as it was written.
        let tabs = "/** @typedef {import(\"../types/app\").Tab} Tab */\n/** @typedef {Tab[]} Tabs */\n/** @param {Tabs | null} a */\nexport function f(a) {}";
        let why = refusal(tabs);
        assert!(why.starts_with("f: a: Tabs | null, which is (import(\"../types/app\").Tab[]) | null:"), "{why}");
    }
    #[test]
    fn keys_members_and_callback_names_are_not_names_and_cycles_and_long_aliases_are_seen_through() {
        let mode = "/** @typedef {\"a\" | \"b\"} Mode */\n/** @typedef {import(\"../types/app\").Tab} Tab */\n";
        for ty in [
            "Pick<Opts, \"a\">",
            "Omit<{ a: string, b: number }, \"b\">",
            "Exclude<string, \"x\">",
            "(HTMLElementTagNameMap)[\"dialog\"]",
            "HTMLElementTagNameMap[\"dialog\" | \"details\"]",
            "(Mode) => void",
            "(Mode, Tab) => void",
            "<Mode>(x: Mode) => Mode",
        ] {
            // Not a set of names, though no call is checked against it either.
            let why = refusal(&format!("{mode}/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
            assert!(why.contains("no call can be checked against this type"), "{ty}: {why}");
        }
        for ty in [
            "Exclude<\"a\" | \"b\", \"a\">",
            "boolean extends true ? Mode : number",
            "[number, ...Mode[]]",
            "(x: Mode) => void",
            "readonly [Mode, number]",
            "readonly [\"a\" | \"b\", number]",
            "T extends [\"a\"] ? 1 : 2",
            "Extract<string, \"a\" | \"b\">",
            "`${Mode}`",
            "`item-${\"a\" | \"b\"}`",
        ] {
            let why = refusal(&format!("{mode}/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
            assert!(why.contains("one of several names"), "{ty}: {why}");
        }
        let why = refusal(&format!("{mode}/** @param {{[number, ...Tab[]]}} a */\nexport function f(a) {{}}"));
        assert!(why.contains("generated declaration"), "{why}");
        // Spaces where tsc allows them read as without.
        let (handlers, _) =
            parse("/** @param {import ( \"../types/app\" ).Tab} a @param {Message <\"count\">} b @param {`item-${string}`} c */\nexport function f(a, b, c) {}")
                .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Generated { name: "Tab".into(), import: "../types/app".into() });
        assert!(
            matches!(&handlers[0].params[1].1, Param::Checked(p) if p.starts_with("ts::Message")),
            "{:?}",
            handlers[0].params
        );
        assert!(unchecked_call(&handlers[0].params[2].1), "a template literal type");
        let (handlers, _) = parse(
            "/** @param {import  (\t\"../types/app\"\n  )  .  Tab} a @param {Message\t <\"count\">} b */\nexport function f(a, b) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Generated { name: "Tab".into(), import: "../types/app".into() });
        assert!(
            matches!(&handlers[0].params[1].1, Param::Checked(p) if p.starts_with("ts::Message")),
            "{:?}",
            handlers[0].params
        );
        // A path keeps its own spaces, and a word that ends in `import` is not one.
        assert_eq!(tidy("import ( \"a b\" ).X | reimport (x)"), "import(\"a b\").X | reimport (x)");
        // A template typedef with an apostrophe, written into another template's `${..}`.
        let (handlers, _) =
            parse("/** @typedef {`it's-${number}`} A */\n/** @param {`${A}`} a */\nexport function f(a) {}").unwrap();
        assert!(unchecked_call(&handlers[0].params[0].1), "{:?}", handlers[0].params);
        // Aliases that refer to each other: what any of them holds is seen in each.
        for (leaf, what) in
            [("\"x\" | \"y\"", "one of several names"), ("import(\"../types/app\").Leaf", "generated declaration")]
        {
            let trees = format!(
                "/** @typedef {{{leaf}}} Leaf */\n/** @typedef {{Leaf | Forest}} Tree */\n/** @typedef {{Tree[]}} Forest */\n"
            );
            for ty in ["Tree", "Forest", "Forest | null", "[Forest, number]"] {
                let why = refusal(&format!("{trees}/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
                assert!(why.contains(what), "{leaf} {ty}: {why}");
            }
        }
        // An alias past 64 KB written out is still seen through.
        for (base, what) in
            [("\"x\" | \"y\"", "one of several names"), ("import(\"../types/app\").Leaf", "generated declaration")]
        {
            let mut source = format!("/** @typedef {{{base}}} L0 */\n");
            for i in 1..=20 {
                source += &format!("/** @typedef {{[L{0}, L{0}]}} L{i} */\n", i - 1);
            }
            for ty in ["L10", "L14", "L20 | null"] {
                let why = refusal(&format!("{source}/** @param {{{ty}}} a */\nexport function f(a) {{}}"));
                assert!(why.contains(what), "{base} {ty}: {why}");
            }
        }
        // A refused parameter does not stop the script compiling: an export only other scripts
        // import is the script's to type, and only a call to it does not compile.
        let (handlers, _) =
            parse("/** @param {\"a\" | \"b\"} mode @param {number} n */\nexport function refundOf(mode, n) {}").unwrap();
        assert!(
            matches!(&handlers[0].params[0].1, Param::Refused(why) if why.starts_with("refundOf: mode:")),
            "{:?}",
            handlers[0].params
        );
        assert_eq!(handlers[0].params[1].1, Param::Checked("ts::Number".into()));
        // Many names behind one long alias, and a generic arrow with many brackets, in about linear time.
        linear("a long alias", 20_000, |n| {
            let names = (0..n).map(|i| format!("N{i}")).collect::<Vec<_>>().join(" | ");
            let source = format!("/** @typedef {{{names}}} Big */\n/** @typedef {{[Big, Big]}} Two */\n/** @param {{Two}} a */\nexport function f(a) {{}}");
            parse(&source).unwrap();
        });
        linear("nested brackets", 4000, |n| {
            let nested = format!("<T>(x: {}T{}) => T", "Array<".repeat(n), ">".repeat(n));
            parse(&format!("/** @param {{{nested}}} a */\nexport function f(a) {{}}")).unwrap();
        });
        // Many generated declarations in one type are read in one pass.
        linear("many generated declarations", 20_000, |n| {
            let many = (0..n).map(|i| format!("{{ k{i}: import(\"../types/app\").T{i} }}")).collect::<Vec<_>>().join(" | ");
            let why = refusal(&format!("/** @param {{{many}}} a */\nexport function f(a) {{}}"));
            assert!(why.contains("generated declaration"));
        });
    }

    #[test]
    fn a_message_parameter_is_checked_by_its_argument_names() {
        let (handlers, _) = parse(
            "/** @param {Message<\"total\" | \"count\">} label @param {Message<count>} odd */\nexport function f(label, odd) {}",
        )
        .unwrap();
        assert_eq!(handlers[0].params[0].1, Param::Checked(format!("ts::Message<{}u64>", message_id(&["count", "total"]))));
        assert_eq!(message_id(&["total", "count"]), message_id(&["count", "total"]), "the order does not matter");
        assert!(unchecked_call(&handlers[0].params[1].1), "not a union of names");
        let (camel, _) = parse("/** @param {Message<\"updatedAt\">} label */\nexport function f(label) {}").unwrap();
        assert_eq!(
            camel[0].params[0].1,
            Param::Checked(format!("ts::Message<{}u64>", message_id(&["updatedAt"]))),
            "the catalog's name"
        );
    }

    #[test]
    fn holds_names_the_view_its_rows_are() {
        let source =
            "/** @param {Holds<Row, HTMLTableSectionElement>} body @param {Holds<Row>} any @param {Holds<Row, Thing>} odd */
export function f(body, any, odd) {}";
        let (handlers, _) = parse(source).unwrap();
        let row = view_id("Row");
        // FNV-1a's published values, as corten::script::view_id computes them.
        assert_eq!((view_id(""), view_id("a")), (0xcbf2_9ce4_8422_2325, 0xaf63_dc4c_8601_ec8c));
        assert_eq!(
            handlers[0].params,
            [
                (
                    "body".to_string(),
                    Param::Checked(format!("ts::Holds<::corten::script::el::HTMLTableSectionElement, {row}u64>"))
                ),
                ("any".to_string(), Param::Checked(format!("ts::Holds<::corten::script::el::HTMLElement, {row}u64>"))),
                (
                    "odd".to_string(),
                    Param::Refused(format!("f: odd: {}", unchecked("Holds<Row, Thing>", "Holds<Row, Thing>", true)))
                ),
            ]
        );
    }

    #[test]
    fn untyped_parameters_and_other_exports_are_errors() {
        assert!(parse("export function f(a) {}").unwrap_err().1.contains("give a a type"));
        assert!(parse("export const x = 1;").unwrap_err().1.contains("exports only functions"));
        assert!(parse("/** @param {Element} a */\nexport function f({ a }) {}").unwrap_err().1.contains("plain names"));
        let (union, _) = parse("/** @param {HTMLAnchorElement | HTMLButtonElement} tab */\nexport function f(tab) {}").unwrap();
        assert!(matches!(&union[0].params[0].1, Param::Checked(t) if t == "el::HTMLElement"));
    }

    #[test]
    fn typedefs_of_elements_are_groups_and_imported_events_are_rust_types() {
        let source = r#"import { keep } from "corten";
import { RowToggled, Saved as Done } from "corten/events";
/** @typedef {import("corten/events").Cleared} Cleared */

/**
 * The grid's selection controls.
 * @typedef {object} Selection
 * @property {HTMLTableRowElement[]} rows
 * @property {HTMLInputElement} all
 */

/** @typedef {{ count: HTMLOutputElement; label: string }} Counter */
/** @typedef {{ id: string, qty: number }} Level */
/** @typedef {{ entity: string, selected: Message<"count"> }} Count */

/** @param {RowToggled} event @param {Selection} sel @param {Counter} c @param {Level} level @param {Done} done @param {Cleared} cleared @param {Count} n */
export function toggled(event, sel, c, level, done, cleared, n) {}
"#;
        let (handlers, groups) = parse(source).unwrap();
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            ["Selection", "Counter", "Count"],
            "a typedef of plain values stays JSON; one with a message is a group"
        );
        assert_eq!(groups[0].doc, "The grid's selection controls.");
        assert_eq!(
            groups[0].fields[0],
            ("rows".into(), Param::Checked("ts::Array<::corten::script::el::HTMLTableRowElement>".into()))
        );
        assert_eq!(groups[1].fields[1], ("label".into(), Param::Checked("ts::String".into())));
        let params: Vec<&Param> = handlers[0].params.iter().map(|(_, p)| p).collect();
        assert_eq!(
            params,
            [
                &Param::Event("RowToggled".into()),
                &Param::Group("Selection".into()),
                &Param::Group("Counter".into()),
                &Param::Refused(format!("toggled: level: {}", unchecked("Level", "Level", false))),
                &Param::Event("Saved".into()),
                &Param::Event("Cleared".into()),
                &Param::Group("Count".into()),
            ]
        );
        // Served with the script: the classes it imports when it runs, not a JSDoc type's.
        let (_, _, imports, _) = parse_all(source).unwrap();
        assert_eq!(imports, ["RowToggled", "Saved"]);
        // Comments between the names, and an import in a comment, are not imports.
        let commented = "/* import { Old } from \"corten/events\"; */\nimport {\n  Added, // the row's\n  /* kept */ Removed,\n} from \"corten/events\";\nexport function f() {}\n";
        assert_eq!(parse_all(commented).unwrap().2, ["Added", "Removed"]);
    }

    #[test]
    fn a_script_of_the_same_directory_is_a_sibling() {
        let source = "import { loadStripe } from \"./stripe.js\";\nimport \"./theme.js\";\nimport {\n  a,\n} from './stripe.js';\nimport { keep } from \"corten\";\nimport { b } from \"../app.js\";\nimport { c } from \"./sub/x.js\";\nimport d, { e } from \"./default.js\";\nimport * as all from \"./all.js\";\nexport function f() {}\n";
        assert_eq!(parse_all(source).unwrap().3, ["stripe", "theme", "default", "all"]);
        // Without semicolons, each import ends at its closing quote: nothing after it is lost.
        let bare = "import \"./theme.js\"\nimport { a } from \"./stripe.js\"\nexport function f() {}\nexport function g() {}\n";
        let (handlers, _, _, siblings) = parse_all(bare).unwrap();
        assert_eq!(siblings, ["theme", "stripe"]);
        assert_eq!(handlers.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["f", "g"]);
    }

    /// `corten/keys` is served only to apps whose listed scripts need it: a static import or an
    /// `import()` of it makes it one of the script's imports, and one in a comment does not.
    #[test]
    fn a_script_that_imports_corten_keys_has_it_among_its_imports() {
        const KEYS: &str = "corten-keys";
        let fixed = "import { shortcut } from \"corten/keys\";\nexport function f() {}\n";
        assert_eq!(parse_all(fixed).unwrap().3, [KEYS]);
        let late = "export async function f() {\n  const { shortcut } = await import('corten/keys');\n}\n";
        assert_eq!(parse_all(late).unwrap().3, [KEYS]);
        let both = "import { shortcut } from 'corten/keys';\nexport async function f() { await import(\"corten/keys\"); }\n";
        assert_eq!(parse_all(both).unwrap().3, [KEYS]);
        let commented = "// import(\"corten/keys\")\n/* import { shortcut } from \"corten/keys\"; */\nexport function f() {}\n";
        assert!(parse_all(commented).unwrap().3.is_empty());
        // The rule corten's startup check applies: any quoted or backticked `corten/keys` in code.
        let spaced = "export async function f() {\n  void import( \"corten/keys\" );\n}\n";
        assert_eq!(parse_all(spaced).unwrap().3, [KEYS]);
        let ticked = "export async function f() {\n  await import(`corten/keys`);\n}\n";
        assert_eq!(parse_all(ticked).unwrap().3, [KEYS]);
    }

    /// `corten/read` is served the same way: only to apps whose listed scripts import it.
    #[test]
    fn a_script_that_imports_corten_read_has_it_among_its_imports() {
        let fixed = "import { read } from \"corten/read\";\nexport function f() {}\n";
        assert_eq!(parse_all(fixed).unwrap().3, ["corten-read"]);
        let late = "export async function f() {\n  const { read } = await import('corten/read');\n}\n";
        assert_eq!(parse_all(late).unwrap().3, ["corten-read"]);
        let both = "import { shortcut } from \"corten/keys\";\nimport { read, ReadError } from \"corten/read\";\nexport function f() {}\n";
        assert_eq!(parse_all(both).unwrap().3, ["corten-keys", "corten-read"]);
        // A type imported in JSDoc alone loads nothing.
        let typed = "/** @import { ScreenUrl } from \"corten/read\" */\nexport function f() {}\n";
        assert!(parse_all(typed).unwrap().3.is_empty());
    }

    #[test]
    fn a_library_script_may_import_corten_keys_but_not_a_sibling_without_its_prefix() {
        let names = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(unprefixed("ui", &names(&["ui.listbox", "corten-keys", "corten-read"])), None);
        assert_eq!(unprefixed("ui", &names(&["corten-keys", "listbox"])), Some("listbox"));
        assert_eq!(unprefixed("ui", &names(&["uix.listbox"])), Some("uix.listbox"));
    }
}
