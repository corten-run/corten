//! `#[derive(ToJson)]`: a struct or an enum written as JSON, laid out when the crate compiles.
//!
//! The keys, quotes, colons and commas between two values are merged into one byte string, so the
//! generated code copies a literal, writes a value, copies the next literal: `{"id":"`, the id,
//! `","count":`, the count, `}`. A string field's quotes go in the literals around it. Commas are
//! decided here too, except after a field that may be left out (`skip_serializing_if`) or a
//! flattened one before any that is always written, where a flag decides them.
//!
//! A struct with named fields also implements `ToJsonMembers`: its members without the braces,
//! which a `#[serde(flatten)]` field of another derived struct writes in place.
//!
//! `#[serde(...)]` is read so the JSON is what serde writes; an attribute that changes serde's
//! output in a way this does not follow is a compile error.

use proc_macro::{Delimiter, Group, Ident, Literal, Span, TokenStream, TokenTree};

use crate::{
    component::split,
    derive::parse_item,
    tokens::{err, is_ident, is_punct, parens, q, string_value, Error},
};

pub fn expand(input: TokenStream) -> Result<TokenStream, Error> {
    let item = parse_item(input, "ToJson", true)?;
    let container = Container::read(&item.attrs, item.is_enum)?;
    use crate::schema::Body as Schema;
    // A struct with named fields: what writes its members alone, for a struct that flattens it.
    let mut members_body = None;
    // An externally tagged enum of unit variants writes each as its name, a JSON string: a key.
    let mut key = false;
    // What is asked of each field it writes, which decides whether it writes well-formed JSON.
    let mut well: Vec<TokenStream> = Vec::new();
    let schema;
    let body = if item.is_enum {
        let Some(body) = &item.body else { return err(item.name.span(), "ToJson: expected the enum's variants") };
        let (code, variants) = enumeration(&container, body, &mut well)?;
        let tagging = match (&container.tag, &container.content, container.untagged) {
            (_, _, true) => crate::schema::Tagging::Untagged,
            (Some(t), Some(c), _) => crate::schema::Tagging::Adjacent(t.clone(), c.clone()),
            (Some(t), None, _) => crate::schema::Tagging::Internal(t.clone()),
            (None, _, false) => crate::schema::Tagging::External,
        };
        key = matches!(tagging, crate::schema::Tagging::External)
            && !variants.is_empty()
            && variants.iter().all(|v| matches!(v.shape, crate::schema::VShape::Unit));
        schema = Schema::Enum { tagging, variants };
        code
    } else if let Some(fields) = &item.tuple {
        let fields = parse_fields(fields, false)?;
        well.extend(fields.iter().filter(|f| !f.skip).map(|f| well_formed(f, false)));
        let shown: Vec<TokenStream> = fields.iter().filter(|f| !f.skip).map(|f| f.ty.iter().cloned().collect()).collect();
        schema = match (container.transparent || fields.len() == 1, shown.as_slice()) {
            (true, [only]) => Schema::Value(only.clone()),
            _ => Schema::Tuple(shown),
        };
        if container.transparent {
            transparent(&fields, item.name.span())?
        } else {
            let mut gen = Gen::default();
            tuple(&mut gen, &fields, self_field)?;
            gen.finish()
        }
    } else if let Some(fields) = &item.body {
        let fields = parse_fields(fields, true)?;
        // A transparent struct writes its one field as itself, whatever `flatten` says of it.
        well.extend(fields.iter().filter(|f| !f.skip).map(|f| well_formed(f, f.flatten && !container.transparent)));
        schema = if container.transparent {
            match fields.iter().find(|f| !f.skip) {
                Some(f) => Schema::Value(f.ty.iter().cloned().collect()),
                None => Schema::Unit,
            }
        } else {
            Schema::Object {
                fields: schema_fields(&fields, container.rename_all.as_deref(), container.default.as_ref()),
                deny_unknown: container.deny_unknown_fields,
            }
        };
        if container.transparent {
            transparent(&fields, item.name.span())?
        } else {
            let mut gen = Gen::default();
            object(&mut gen, b"{", Comma::First, &fields, container.rename_all.as_deref(), self_field);
            let mut inner = Gen::default();
            let end = members(&mut inner, Comma::Runtime, &fields, container.rename_all.as_deref(), self_field);
            inner.code(if end == Comma::After { q("false", &[]) } else { q("__corten_first", &[]) });
            members_body = Some(inner.finish());
            gen.finish()
        }
    } else {
        schema = Schema::Unit;
        q("__OUT.extend_from_slice(b\"null\");", &[])
    };

    // Each type parameter must be ToJson itself (and describe itself, for the schema).
    let where_clause = bounded(&item.impl_generics, &item.where_clause, "::corten::json::ToJson");
    let schema_where = bounded(&item.impl_generics, &item.where_clause, "::corten::json::schema::ToJsonSchema");
    let schema = crate::schema::expand(
        crate::schema::Side::Write,
        &item.name,
        &item.impl_generics,
        &item.type_generics,
        &schema_where,
        &crate::schema::doc(&item.attrs),
        &schema,
    );
    // `true && ..` over its fields, each type expanded once per question even when a field holds
    // it again (a tree, a cycle). The key is the type's name and this definition's own static, as
    // names are not unique.
    let mut fields = q("true", &[]);
    for asks in well {
        fields.extend(q("&& __A0", &[asks]));
    }
    let well = q(
        "static __CORTEN_MARK: ::core::sync::atomic::AtomicU8 = ::core::sync::atomic::AtomicU8::new(0);
        ::corten::json::__private::well_formed(&__CORTEN_MARK, ::core::any::type_name::<Self>(), || __A0)",
        &[fields],
    );
    let mut out = q("#[automatically_derived] impl", &[]);
    out.extend(item.impl_generics.clone());
    out.extend(q("::corten::json::ToJson for", &[]));
    out.extend([TokenTree::Ident(item.name.clone())]);
    out.extend(item.type_generics.clone());
    out.extend(where_clause.clone());
    out.extend([TokenTree::Group(Group::new(
        Delimiter::Brace,
        q(
            "#[allow(unused_assignments, unused_mut, unused_variables)]
            fn write_json(&self, __OUT: &mut ::std::vec::Vec<u8>) {
                use ::corten::json::__private::{ViaSerialize as _, ViaToJson as _};
                __A0
            }
            fn __json_size() -> ::core::option::Option<&'static ::corten::json::__private::SizeHint> {
                ::std::thread_local! {
                    static SIZE: ::core::cell::Cell<::corten::json::__private::Written> = const { ::core::cell::Cell::new(::corten::json::__private::Written::NEW) };
                }
                ::core::option::Option::Some(&SIZE)
            }
            fn __well_formed() -> bool {
                #[allow(unused_imports)]
                use ::corten::json::__private::{HandMembers as _, WellMembers as _, WellSerialize as _, WellToJson as _};
                __A1
            }",
            &[body, well],
        ),
    ))]);
    if key {
        out.extend(q("#[automatically_derived] impl", &[]));
        out.extend(item.impl_generics.clone());
        out.extend(q("::corten::json::JsonKey for", &[]));
        out.extend([TokenTree::Ident(item.name.clone())]);
        out.extend(item.type_generics.clone());
        out.extend(where_clause.clone());
        out.extend([TokenTree::Group(Group::new(
            Delimiter::Brace,
            q(
                "#[inline]
                fn write_key(&self, __OUT: &mut ::std::vec::Vec<u8>) {
                    ::corten::json::ToJson::write_json(self, __OUT)
                }
                fn __well_formed() -> bool {
                    true
                }",
                &[],
            ),
        ))]);
    }
    if let Some(members_body) = members_body {
        out.extend(q("#[automatically_derived] impl", &[]));
        out.extend(item.impl_generics.clone());
        out.extend(q("::corten::json::ToJsonMembers for", &[]));
        out.extend([TokenTree::Ident(item.name.clone())]);
        out.extend(item.type_generics.clone());
        out.extend(where_clause.clone());
        out.extend([TokenTree::Group(Group::new(
            Delimiter::Brace,
            q(
                "#[allow(unused_assignments, unused_mut, unused_variables)]
                fn write_json_members(&self, __OUT: &mut ::std::vec::Vec<u8>, mut __corten_first: bool) -> bool {
                    use ::corten::json::__private::{ViaSerialize as _, ViaToJson as _};
                    __A0
                }",
                &[members_body],
            ),
        ))]);
        out.extend(q("#[automatically_derived] impl", &[]));
        out.extend(item.impl_generics.clone());
        out.extend(q("::corten::json::__private::DerivedMembers for", &[]));
        out.extend([TokenTree::Ident(item.name.clone())]);
        out.extend(item.type_generics.clone());
        out.extend(where_clause);
        out.extend(q("{}", &[]));
    }
    out.extend(schema);
    Ok(out)
}

/// `where_clause` with `Param: bound` added for each type parameter.
pub(crate) fn bounded(impl_generics: &TokenStream, where_clause: &TokenStream, bound: &str) -> TokenStream {
    let mut where_clause = where_clause.clone();
    let params = type_params(impl_generics);
    if !params.is_empty() {
        if where_clause.is_empty() {
            where_clause.extend(q("where", &[]));
        } else if !matches!(where_clause.clone().into_iter().last(), Some(TokenTree::Punct(p)) if p.as_char() == ',') {
            where_clause.extend(q(",", &[]));
        }
        for param in params {
            where_clause.extend([TokenTree::Ident(param)]);
            where_clause.extend(q(":", &[]));
            where_clause.extend(bound.parse::<TokenStream>().expect("a path"));
            where_clause.extend(q(",", &[]));
        }
    }
    where_clause
}

/// The type parameters (not lifetimes or consts) of `<'a, T: X, const N: usize>`.
pub(crate) fn type_params(impl_generics: &TokenStream) -> Vec<Ident> {
    let tokens: Vec<TokenTree> = impl_generics.clone().into_iter().collect();
    if tokens.len() < 2 {
        return Vec::new();
    }
    let inner: TokenStream = tokens[1..tokens.len() - 1].iter().cloned().collect();
    split(inner, ',')
        .into_iter()
        .filter_map(|param| match param.first() {
            Some(TokenTree::Ident(id)) if id.to_string() != "const" => Some(id.clone()),
            _ => None,
        })
        .collect()
}

// ---- #[serde(...)] ----

pub(crate) enum Value {
    Bare,
    Str(String),
    /// `key(...)`, with what is inside the parentheses.
    Group(TokenStream),
}

pub(crate) struct Arg {
    pub(crate) key: String,
    pub(crate) value: Value,
    pub(crate) span: Span,
}

impl Arg {
    fn string(&self) -> Result<String, Error> {
        match &self.value {
            Value::Str(s) => Ok(s.clone()),
            _ => err(self.span, format!("ToJson: use #[serde({} = \"...\")]", self.key)),
        }
    }

    fn unsupported<T>(&self) -> Result<T, Error> {
        err(
            self.span,
            format!(
                "ToJson: #[serde({})] changes what serde writes in a way ToJson does not follow; implement ToJson by hand for this type",
                self.key
            ),
        )
    }
}

fn serde_args(attrs: &[Group]) -> Result<Vec<Arg>, Error> {
    serde_args_for(attrs, "ToJson")
}

/// The arguments of every `#[serde(...)]` in `attrs`; `derive` names the derive in errors.
pub(crate) fn serde_args_for(attrs: &[Group], derive: &str) -> Result<Vec<Arg>, Error> {
    let mut out = Vec::new();
    for attr in attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        let (Some(TokenTree::Ident(path)), Some(TokenTree::Group(args))) = (tokens.first(), tokens.get(1)) else { continue };
        if path.to_string() != "serde" {
            continue;
        }
        for arg in split(serde_tokens(args.stream()).collect(), ',') {
            let Some(TokenTree::Ident(key)) = arg.first() else {
                return err(args.span(), format!("{derive}: expected #[serde(key)] or #[serde(key = \"value\")]"));
            };
            let name = key.to_string();
            let span = key.span();
            let value = match arg.as_slice() {
                [_] => Value::Bare,
                [_, TokenTree::Punct(p), rhs @ ..] if p.as_char() == '=' => {
                    Value::Str(serde_arg_string(derive, &name, span, rhs)?)
                }
                [_, TokenTree::Group(g)] => Value::Group(g.stream()),
                _ => return err(span, format!("{derive}: expected #[serde(key)] or #[serde(key = \"value\")]")),
            };
            out.push(Arg { key: name, value, span });
        }
    }
    Ok(out)
}

// An empty `$vis:vis` from `macro_rules!` contributes no tokens to the serde attribute.
fn serde_tokens(tokens: TokenStream) -> impl Iterator<Item = TokenTree> {
    tokens
        .into_iter()
        .filter(|token| !matches!(token, TokenTree::Group(g) if g.delimiter() == Delimiter::None && g.stream().is_empty()))
}

fn serde_arg_string(derive: &str, name: &str, span: Span, rhs: &[TokenTree]) -> Result<String, Error> {
    // A forwarded value (`rename_all = $rule`) may be wrapped in an invisible group.
    if let [TokenTree::Group(g)] = rhs {
        if g.delimiter() == Delimiter::None {
            return serde_arg_string(derive, name, span, &serde_tokens(g.stream()).collect::<Vec<_>>());
        }
    }
    let conversion = derive == "FromJson" && matches!(name, "from" | "try_from" | "into");
    if let [TokenTree::Literal(literal), rest @ ..] = rhs {
        if let Some(suffix) = string_suffix(literal) {
            return err(literal.span(), format!("unexpected suffix `{suffix}` on string literal"));
        }
        if rest.is_empty() {
            if let Some(value) = string_value(literal) {
                return Ok(value);
            }
            if !conversion {
                return err(literal.span(), format!("{derive}: expected a string"));
            }
        }
        // A second literal or an adjacent word (other than a cast) cannot continue this expression.
        if conversion
            && matches!(rest.first(), Some(TokenTree::Ident(_) | TokenTree::Literal(_)))
            && !is_ident(rest.first(), "as")
        {
            return err(rest[0].span(), "expected `,`");
        }
    }
    if conversion {
        return match rhs.first() {
            None => err(span, "unexpected end of input, expected an expression"),
            Some(first) => err(first.span(), format!("expected serde {name} attribute to be a string: `{name} = \"...\"`")),
        };
    }
    err(span, format!("{derive}: expected #[serde(key)] or #[serde(key = \"value\")]"))
}

fn string_suffix(literal: &Literal) -> Option<String> {
    let text = literal.to_string();
    let (body, tail) = text.rsplit_once('"')?;
    let suffix = if body.starts_with('"') {
        tail
    } else if body.starts_with("r\"") || body.starts_with("r#") {
        tail.trim_start_matches('#')
    } else {
        return None;
    };
    (!suffix.is_empty()).then(|| suffix.to_owned())
}

#[derive(Default)]
struct Container {
    rename_all: Option<String>,
    rename_all_fields: Option<String>,
    transparent: bool,
    tag: Option<String>,
    content: Option<String>,
    untagged: bool,
    /// For the schema: what reading does, which a description of the written JSON shows too.
    deny_unknown_fields: bool,
    default: Option<crate::schema::DefaultValue>,
}

impl Container {
    fn read(attrs: &[Group], is_enum: bool) -> Result<Self, Error> {
        let mut c = Container::default();
        for arg in serde_args(attrs)? {
            match arg.key.as_str() {
                "rename_all" => c.rename_all = Some(rule(&arg)?),
                "rename_all_fields" if is_enum => c.rename_all_fields = Some(rule(&arg)?),
                "transparent" if !is_enum => c.transparent = true,
                "tag" if is_enum => c.tag = Some(arg.string()?),
                "content" if is_enum => c.content = Some(arg.string()?),
                "untagged" if is_enum => c.untagged = true,
                "deny_unknown_fields" => c.deny_unknown_fields = true,
                "default" if !is_enum => c.default = Some(default_expr(&arg)?),
                // What reading does, or the type's own name, which the JSON does not show.
                "rename" | "default" | "crate" | "expecting" | "from" | "try_from" | "variant_identifier"
                | "field_identifier" => {}
                _ => return arg.unsupported(),
            }
        }
        Ok(c)
    }
}

/// A field of a struct or of a variant.
struct Field {
    /// The name, without `r#`; `None` in a tuple.
    name: Option<String>,
    /// The identifier as written (`r#type` stays raw), or the position in a tuple.
    member: TokenTree,
    rename: Option<String>,
    skip: bool,
    skip_if: Option<TokenStream>,
    /// `#[serde(flatten)]`: the field's members written in this object's braces.
    flatten: bool,
    ty: Vec<TokenTree>,
    /// For the schema: its doc comment, and its own `#[serde(default)]`.
    doc: String,
    default: Option<crate::schema::DefaultValue>,
}

fn parse_fields(group: &Group, named: bool) -> Result<Vec<Field>, Error> {
    let mut fields = Vec::new();
    for (index, tokens) in split(group.stream(), ',').into_iter().enumerate() {
        let mut j = 0;
        let mut attrs = Vec::new();
        while is_punct(tokens.get(j), '#') {
            if let Some(TokenTree::Group(g)) = tokens.get(j + 1) {
                attrs.push(g.clone());
            }
            j += 2;
        }
        if is_ident(tokens.get(j), "pub") {
            j += 1;
            if matches!(tokens.get(j), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis) {
                j += 1;
            }
        }
        let (name, member, ty) = if named {
            let (Some(TokenTree::Ident(ident)), true) = (tokens.get(j), is_punct(tokens.get(j + 1), ':')) else {
                return err(group.span(), "ToJson: expected a named field");
            };
            let text = ident.to_string();
            (
                Some(text.strip_prefix("r#").unwrap_or(&text).to_string()),
                TokenTree::Ident(ident.clone()),
                tokens[j + 2..].to_vec(),
            )
        } else {
            (None, TokenTree::Literal(Literal::usize_unsuffixed(index)), tokens[j..].to_vec())
        };
        let doc = crate::schema::doc(&attrs);
        let mut field = Field { name, member, rename: None, skip: false, skip_if: None, flatten: false, ty, doc, default: None };
        let mut flatten_span = None;
        for arg in serde_args(&attrs)? {
            match arg.key.as_str() {
                "flatten" if named => {
                    field.flatten = true;
                    flatten_span = Some(arg.span);
                }
                "rename" => field.rename = Some(arg.string()?),
                "skip" | "skip_serializing" => field.skip = true,
                "skip_serializing_if" if named => match arg.string()?.parse::<TokenStream>() {
                    Ok(path) => field.skip_if = Some(path),
                    Err(_) => return err(arg.span, "ToJson: skip_serializing_if takes a function's path"),
                },
                "default" => field.default = Some(default_expr(&arg)?),
                // Only reading uses these.
                "alias" | "skip_deserializing" | "deserialize_with" | "borrow" => {}
                _ => return arg.unsupported(),
            }
        }
        if let (Some(span), true) = (flatten_span, field.rename.is_some() || field.skip_if.is_some()) {
            return err(
                span,
                "ToJson: a flattened field has no key of its own and is always written; remove rename or skip_serializing_if",
            );
        }
        fields.push(field);
    }
    Ok(fields)
}

/// `#[serde(default)]` or `#[serde(default = "path")]`.
fn default_expr(arg: &Arg) -> Result<crate::schema::DefaultValue, Error> {
    match &arg.value {
        Value::Bare => Ok(crate::schema::DefaultValue::Trait),
        Value::Str(path) => match path.parse::<TokenStream>() {
            Ok(path) => Ok(crate::schema::DefaultValue::Path(path)),
            Err(_) => err(arg.span, "ToJson: default takes a function's path"),
        },
        Value::Group(_) => err(arg.span, "ToJson: use #[serde(default)] or #[serde(default = \"path\")]"),
    }
}

/// The written fields as the schema describes them: those not skipped, by key.
fn schema_fields(
    fields: &[Field],
    rule: Option<&str>,
    container_default: Option<&crate::schema::DefaultValue>,
) -> Vec<crate::schema::SchemaField> {
    fields
        .iter()
        .filter(|f| !f.skip)
        .map(|f| crate::schema::SchemaField {
            key: if f.flatten { String::new() } else { field_key(f, rule) },
            ty: f.ty.iter().cloned().collect(),
            doc: f.doc.clone(),
            default: crate::schema::left_out(
                f.default.as_ref(),
                container_default,
                &f.ty.iter().cloned().collect(),
                &f.member.clone().into(),
            ),
            skip_if: f.skip_if.clone(),
            flatten: f.flatten,
        })
        .collect()
}

/// A named field's key: its `rename`, or its name under the container's rule.
fn field_key(field: &Field, rule: Option<&str>) -> String {
    let name = field.name.as_deref().expect("named fields");
    match (&field.rename, rule) {
        (Some(rename), _) => rename.clone(),
        (None, Some(rule)) => field_rule(name, rule),
        (None, None) => name.to_string(),
    }
}

// ---- rename_all, as serde applies it ----

pub(crate) const RULES: [&str; 8] = [
    "lowercase",
    "UPPERCASE",
    "PascalCase",
    "camelCase",
    "snake_case",
    "SCREAMING_SNAKE_CASE",
    "kebab-case",
    "SCREAMING-KEBAB-CASE",
];

fn rule(arg: &Arg) -> Result<String, Error> {
    let rule = arg.string()?;
    if !RULES.contains(&rule.as_str()) {
        return err(arg.span, format!("ToJson: unknown rename_all rule {rule:?}; serde's are {}", RULES.join(", ")));
    }
    Ok(rule)
}

/// A snake_case field name under a rule (serde's `RenameRule::apply_to_field`).
pub(crate) fn field_rule(field: &str, rule: &str) -> String {
    match rule {
        "lowercase" | "snake_case" => field.to_string(),
        "UPPERCASE" | "SCREAMING_SNAKE_CASE" => field.to_ascii_uppercase(),
        "kebab-case" => field.replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => field.to_ascii_uppercase().replace('_', "-"),
        "PascalCase" | "camelCase" => {
            let mut pascal = String::new();
            let mut capitalize = true;
            for ch in field.chars() {
                if ch == '_' {
                    capitalize = true;
                } else if capitalize {
                    pascal.push(ch.to_ascii_uppercase());
                    capitalize = false;
                } else {
                    pascal.push(ch);
                }
            }
            if rule == "camelCase" {
                lower_first(&pascal)
            } else {
                pascal
            }
        }
        _ => unreachable!("checked by rule()"),
    }
}

/// A PascalCase variant name under a rule (serde's `RenameRule::apply_to_variant`).
pub(crate) fn variant_rule(variant: &str, rule: &str) -> String {
    let snake = || {
        let mut snake = String::new();
        for (i, ch) in variant.char_indices() {
            if i > 0 && ch.is_uppercase() {
                snake.push('_');
            }
            snake.push(ch.to_ascii_lowercase());
        }
        snake
    };
    match rule {
        "PascalCase" => variant.to_string(),
        "lowercase" => variant.to_ascii_lowercase(),
        "UPPERCASE" => variant.to_ascii_uppercase(),
        "camelCase" => lower_first(variant),
        "snake_case" => snake(),
        "SCREAMING_SNAKE_CASE" => snake().to_ascii_uppercase(),
        "kebab-case" => snake().replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => snake().to_ascii_uppercase().replace('_', "-"),
        _ => unreachable!("checked by rule()"),
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_ascii_lowercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// `text` as a JSON string, quotes included, escaped as serde_json escapes.
fn json_string(text: &str) -> Vec<u8> {
    let mut out = vec![b'"'];
    for ch in text.chars() {
        match ch {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            c if (c as u32) < 0x20 => out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes()),
            c => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out.push(b'"');
    out
}

// ---- Output ----

enum Part {
    Literal(Vec<u8>),
    Code(TokenStream),
}

/// The write as a list of literals and code; neighbouring literals merge.
#[derive(Default)]
struct Gen {
    parts: Vec<Part>,
}

impl Gen {
    fn lit(&mut self, bytes: &[u8]) {
        match self.parts.last_mut() {
            Some(Part::Literal(last)) => last.extend_from_slice(bytes),
            _ => self.parts.push(Part::Literal(bytes.to_vec())),
        }
    }

    fn code(&mut self, code: TokenStream) {
        self.parts.push(Part::Code(code));
    }

    fn finish(self) -> TokenStream {
        let mut out = TokenStream::new();
        for part in self.parts {
            out.extend(match part {
                Part::Literal(bytes) => {
                    q("__OUT.extend_from_slice(__A0);", &[TokenTree::Literal(Literal::byte_string(&bytes)).into()])
                }
                Part::Code(code) => code,
            });
        }
        out
    }
}

/// `&self.field`.
fn self_field(field: &Field) -> TokenStream {
    let mut access = q("&self.", &[]);
    access.extend([field.member.clone()]);
    access
}

/// A `String` or `&str` (by its path's last name, without generics), whose quotes can go in the
/// literals around it. Anything else, a `str` newtype included, writes itself.
fn is_string(ty: &[TokenTree]) -> bool {
    let mut i = 0;
    let reference = is_punct(ty.first(), '&');
    if reference {
        i = 1;
        if is_punct(ty.get(1), '\'') {
            i = 3;
        }
        if is_ident(ty.get(i), "mut") {
            i += 1;
        }
    }
    let path = &ty[i.min(ty.len())..];
    let plain = !path.is_empty()
        && path.iter().all(|t| matches!(t, TokenTree::Ident(_)) || matches!(t, TokenTree::Punct(p) if p.as_char() == ':'));
    match path.last() {
        Some(TokenTree::Ident(last)) if plain => last.to_string() == "String" || (reference && last.to_string() == "str"),
        _ => false,
    }
}

/// Writes the value `access` points to.
fn value(gen: &mut Gen, ty: &[TokenTree], access: TokenStream) {
    if is_string(ty) {
        gen.lit(b"\"");
        gen.code(q("::corten::json::__private::str_body(__OUT, __A0);", &[access]));
        gen.lit(b"\"");
    } else {
        gen.code(q("(&::corten::json::__private::Field(__A0)).__write(__OUT);", &[access]));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Comma {
    /// Nothing written yet.
    First,
    /// Something written: the next field starts with a comma.
    After,
    /// Decided when it runs: only fields that may be left out have come so far.
    Runtime,
}

/// Whether what is written for the field is well formed, asked of what writes it: its type's
/// `ToJsonMembers` where its members are written, or else its `ToJson`, or serde where it has none
/// (as `value` does).
fn well_formed(field: &Field, members: bool) -> TokenStream {
    let ty = field.ty.iter().cloned().collect();
    let asks = match members {
        true => "(&::corten::json::__private::Type::<__A0>(::core::marker::PhantomData)).__members_well_formed()",
        false => "(&::corten::json::__private::Type::<__A0>(::core::marker::PhantomData)).__well_formed()",
    };
    q(asks, &[ty])
}

/// `open`, then the fields as `"key":value` pairs, then `}`.
fn object(
    gen: &mut Gen,
    open: &[u8],
    start: Comma,
    fields: &[Field],
    rule: Option<&str>,
    access: impl Fn(&Field) -> TokenStream,
) {
    gen.lit(open);
    members(gen, start, fields, rule, access);
    gen.lit(b"}");
}

/// The fields as `"key":value` pairs, from `start`; returns where the commas stand after them. A
/// flattened field writes its type's members (`ToJsonMembers`), and whether it wrote any is known
/// only when it runs, as for a field that may be left out.
fn members(gen: &mut Gen, start: Comma, fields: &[Field], rule: Option<&str>, access: impl Fn(&Field) -> TokenStream) -> Comma {
    let mut comma = start;
    let shown = fields.iter().filter(|f| !f.skip);
    if start == Comma::First && shown.clone().next().is_some_and(|f| f.skip_if.is_some() || f.flatten) {
        gen.code(q("let mut __corten_first = true;", &[]));
    }
    for field in shown {
        if field.flatten {
            let write = q(
                "::corten::json::ToJsonMembers::write_json_members(__A0, __OUT, __A1)",
                &[access(field), if comma == Comma::After { q("false", &[]) } else { q("__corten_first", &[]) }],
            );
            if comma == Comma::After {
                gen.code(q("__A0;", &[write]));
            } else {
                gen.code(q("__corten_first = __A0;", &[write]));
                comma = Comma::Runtime;
            }
            continue;
        }
        let mut key = json_string(&field_key(field, rule));
        key.push(b':');
        let mut pair = Gen::default();
        match comma {
            Comma::First => {}
            Comma::After => pair.lit(b","),
            Comma::Runtime => pair.code(q("if !__corten_first { __OUT.push(b','); }", &[])),
        }
        pair.lit(&key);
        value(&mut pair, &field.ty, access(field));
        match &field.skip_if {
            None => {
                gen.parts.extend(pair.parts);
                comma = Comma::After;
            }
            Some(path) => {
                if comma != Comma::After {
                    pair.code(q("__corten_first = false;", &[]));
                    comma = Comma::Runtime;
                }
                gen.code(q("if !__A0(__A1) { __A2 }", &[parens(path.clone()), access(field), pair.finish()]));
            }
        }
    }
    comma
}

/// A tuple: one field is its value (a newtype), more are an array.
fn tuple(gen: &mut Gen, fields: &[Field], access: impl Fn(&Field) -> TokenStream) -> Result<(), Error> {
    if let [only] = fields {
        if !only.skip {
            value(gen, &only.ty, access(only));
            return Ok(());
        }
    }
    gen.lit(b"[");
    for (i, field) in fields.iter().filter(|f| !f.skip).enumerate() {
        if i > 0 {
            gen.lit(b",");
        }
        value(gen, &field.ty, access(field));
    }
    gen.lit(b"]");
    Ok(())
}

/// `#[serde(transparent)]`: the one field that is not skipped, as itself.
fn transparent(fields: &[Field], span: Span) -> Result<TokenStream, Error> {
    let mut shown = fields.iter().filter(|f| !f.skip);
    let (Some(field), None) = (shown.next(), shown.next()) else {
        return err(span, "ToJson: #[serde(transparent)] needs exactly one field that is not skipped");
    };
    let mut gen = Gen::default();
    value(&mut gen, &field.ty, self_field(field));
    Ok(gen.finish())
}

fn enumeration(
    container: &Container,
    body: &Group,
    well: &mut Vec<TokenStream>,
) -> Result<(TokenStream, Vec<crate::schema::SchemaVariant>), Error> {
    let mut described = Vec::new();
    if container.content.is_some() && container.tag.is_none() {
        return err(body.span(), "ToJson: #[serde(content = \"...\")] needs tag = \"...\" too");
    }
    if container.untagged && container.tag.is_some() {
        return err(body.span(), "ToJson: an enum is either untagged or tagged");
    }
    let mut arms = TokenStream::new();
    for tokens in crate::component::variants(body.stream()) {
        let mut j = 0;
        let mut attrs = Vec::new();
        while is_punct(tokens.get(j), '#') {
            if let Some(TokenTree::Group(g)) = tokens.get(j + 1) {
                attrs.push(g.clone());
            }
            j += 2;
        }
        let Some(TokenTree::Ident(ident)) = tokens.get(j) else { return err(body.span(), "ToJson: expected a variant") };
        let (mut rename, mut rule) = (None, container.rename_all_fields.clone());
        for arg in serde_args(&attrs)? {
            match arg.key.as_str() {
                "rename" => rename = Some(arg.string()?),
                "rename_all" => rule = Some(self::rule(&arg)?),
                "alias" | "other" | "borrow" | "deserialize_with" => {}
                "skip" | "skip_serializing" => {
                    return err(
                        arg.span,
                        "ToJson: a variant that serde cannot write is not supported; remove the variant or the skip",
                    )
                }
                _ => return arg.unsupported(),
            }
        }
        let name = rename.unwrap_or_else(|| {
            let text = ident.to_string();
            let text = text.strip_prefix("r#").unwrap_or(&text).to_string();
            container.rename_all.as_deref().map_or(text.clone(), |rule| variant_rule(&text, rule))
        });
        let (named, fields) = match tokens.get(j + 1) {
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => (true, Some(parse_fields(g, true)?)),
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis => (false, Some(parse_fields(g, false)?)),
            _ => (false, None),
        };
        if let Some(fields) = &fields {
            well.extend(fields.iter().filter(|f| !f.skip).map(|f| well_formed(f, f.flatten)));
        }
        described.push(crate::schema::SchemaVariant {
            name: name.clone(),
            doc: crate::schema::doc(&attrs),
            shape: match (&fields, named) {
                (None, _) => crate::schema::VShape::Unit,
                (Some(fields), true) => crate::schema::VShape::Struct(schema_fields(fields, rule.as_deref(), None)),
                (Some(fields), false) => {
                    let shown: Vec<TokenStream> =
                        fields.iter().filter(|f| !f.skip).map(|f| f.ty.iter().cloned().collect()).collect();
                    match (fields.len(), shown.as_slice()) {
                        (1, [only]) => crate::schema::VShape::Newtype(only.clone()),
                        _ => crate::schema::VShape::Tuple(shown),
                    }
                }
            },
        });
        let name = json_string(&name);
        let binding = |field: &Field| -> TokenStream {
            let index = match &field.member {
                TokenTree::Literal(l) => l.to_string(),
                TokenTree::Ident(i) => i.to_string(),
                _ => unreachable!(),
            };
            TokenTree::Ident(Ident::new(&format!("__corten_{}", index.trim_start_matches("r#")), Span::call_site())).into()
        };
        // The pattern: `Self::A`, `Self::B(x, _)` or `Self::C { a: x, .. }`.
        let mut pattern = q("Self::", &[]);
        pattern.extend([TokenTree::Ident(ident.clone())]);
        if let Some(fields) = &fields {
            let mut inner = TokenStream::new();
            for field in fields {
                if named {
                    inner.extend([field.member.clone()]);
                    inner.extend(q(":", &[]));
                }
                inner.extend(if field.skip { q("_", &[]) } else { binding(field) });
                inner.extend(q(",", &[]));
            }
            if named {
                inner.extend(q("..", &[]));
            }
            pattern.extend([TokenTree::Group(Group::new(if named { Delimiter::Brace } else { Delimiter::Parenthesis }, inner))]);
        }
        let mut gen = Gen::default();
        let tag = |gen: &mut Gen, tag: &str| {
            gen.lit(b"{");
            gen.lit(&json_string(tag));
            gen.lit(b":");
            gen.lit(&name);
        };
        let span = ident.span();
        match (&fields, named) {
            // A unit variant.
            (None, _) => match (&container.tag, container.untagged) {
                (Some(t), _) => {
                    tag(&mut gen, t);
                    gen.lit(b"}");
                }
                (None, true) => gen.lit(b"null"),
                (None, false) => gen.lit(&name),
            },
            (Some(fields), true) => match (&container.tag, &container.content, container.untagged) {
                (Some(t), None, _) => {
                    let mut open = Vec::new();
                    open.push(b'{');
                    open.extend(json_string(t));
                    open.push(b':');
                    open.extend(&name);
                    object(&mut gen, &open, Comma::After, fields, rule.as_deref(), binding);
                }
                (Some(t), Some(c), _) => {
                    tag(&mut gen, t);
                    gen.lit(b",");
                    gen.lit(&json_string(c));
                    gen.lit(b":");
                    object(&mut gen, b"{", Comma::First, fields, rule.as_deref(), binding);
                    gen.lit(b"}");
                }
                (None, _, true) => object(&mut gen, b"{", Comma::First, fields, rule.as_deref(), binding),
                (None, _, false) => {
                    gen.lit(b"{");
                    gen.lit(&name);
                    gen.lit(b":");
                    object(&mut gen, b"{", Comma::First, fields, rule.as_deref(), binding);
                    gen.lit(b"}");
                }
            },
            (Some(fields), false) => match (&container.tag, &container.content, container.untagged) {
                (Some(_), None, _) => return err(
                    span,
                    "ToJson: an internally tagged enum (tag without content) needs struct or unit variants; use a struct variant",
                ),
                (Some(t), Some(c), _) => {
                    tag(&mut gen, t);
                    gen.lit(b",");
                    gen.lit(&json_string(c));
                    gen.lit(b":");
                    tuple(&mut gen, fields, binding)?;
                    gen.lit(b"}");
                }
                (None, _, true) => tuple(&mut gen, fields, binding)?,
                (None, _, false) => {
                    gen.lit(b"{");
                    gen.lit(&name);
                    gen.lit(b":");
                    tuple(&mut gen, fields, binding)?;
                    gen.lit(b"}");
                }
            },
        }
        arms.extend(pattern);
        arms.extend(q("=> { __A0 }", &[gen.finish()]));
    }
    if arms.is_empty() {
        return Ok((q("match *self {}", &[]), described));
    }
    Ok((q("match self { __A0 }", &[arms]), described))
}
