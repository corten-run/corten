//! `#[derive(Route)]`: a struct whose fields are a URL's parameters.
//!
//! `#[route("/items/{id}")] struct Item<'a> { id: &'a str, tab: Option<&'a str> }`: fields named in
//! the path fill it (percent-encoded); the rest are query parameters (`None` leaves one out).
//! The path is checked here, so a link cannot name a parameter the route does not have. A query
//! parameter's name is the one serde reads (`rename`, `rename_all`), so the link and the handler
//! that deserializes the struct agree.

use proc_macro::TokenStream;

use proc_macro::{Delimiter, Group, Ident, Span, TokenTree};

use crate::{
    derive::{named_fields, parse, string, Field, Item},
    tokens::{err, is_ident, is_punct, literal, q, string_value, Error},
};

pub fn expand(input: TokenStream) -> Result<TokenStream, Error> {
    let item = parse(input, "Route")?;
    if item.is_enum {
        return err(item.name.span(), "Route is derived for a struct: #[route(\"/items/{id}\")] struct Item<'a> { id: &'a str }");
    }
    let fields = match &item.body {
        Some(body) => named_fields(body)?,
        None => Vec::new(),
    };
    let mut fields = fields;
    serde_names(&item.attrs, &mut fields)?;
    check_prefixes(&fields)?;
    // `#[route(query)]`: query parameters shared by several routes, with no path of their own.
    if item.attrs.iter().any(is_route_query) {
        let all: Vec<&Field> = fields.iter().collect();
        let keys = query_keys(&all, false);
        let typed: Vec<(&Field, TokenStream)> =
            fields.iter().map(|f| (f, owned(&f.ty).unwrap_or_else(|| f.ty.iter().cloned().collect()))).collect();
        let describe = describe_body(&typed, &|_| false)?;
        let mut out = item.impl_block(
            "::corten::route::__private::ReadKeys",
            q("const __KEYS: &'static [::corten::route::__private::Key] = &[__A0]; __A1", &[keys, describe]),
        );
        // A set with a name it only reads is a `FromQuery` set's Read: nothing writes it, so it is
        // not a link's set or a route's.
        if !fields.iter().any(is_read_only) {
            let body = query_body(&fields);
            out.extend(item.impl_block(
                "::corten::route::QueryParams",
                q(
                    "#[allow(unused_variables)]
                    fn write_params(&self, __corten_first: &mut bool, __corten_html: bool, __OUT: &mut ::std::string::String) {
                        #[allow(unused_imports)]
                        use ::corten::route::__private::{QueryOption as _, QueryValue as _};
                        __A0
                    }",
                    &[body],
                ),
            ));
        }
        out.extend(check_keys(&item, &all));
        out.extend(read_query(&item, &fields)?);
        return Ok(out);
    }
    // `#[route("/..", get = show)]` outside a routes module: only a routes module routes.
    for attr in &item.attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        if let [TokenTree::Ident(name), TokenTree::Group(args)] = tokens.as_slice() {
            let args: Vec<TokenTree> = args.stream().into_iter().collect();
            if name.to_string() == "route" && args.len() > 1 && matches!(args.first(), Some(TokenTree::Literal(_))) {
                // `"/..", prefetch = ..` is a path's, read below; anything else after the path
                // (a handler) is a routes module's.
                let mut prefetched = false;
                for part in args[1..].split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
                    match part {
                        [] => {}
                        // What `#[corten::routes]` passes for a route that says `patches`, for one
                        // with actions (`post(sku) = ..`), and for one that says `data = SetListing`.
                        [TokenTree::Ident(i)]
                            if i.to_string() == "__patches"
                                || i.to_string() == "__actions"
                                || i.to_string() == "__data"
                                || i.to_string() == "__tool" => {}
                        [key, ..] if is_ident(Some(key), "prefetch") => {
                            if prefetched {
                                return err(key.span(), "prefetch is named twice");
                            }
                            prefetched = true;
                        }
                        // After prefetch, only a handler (`get = show`) or `no_store` is a routes
                        // module's; anything else is the rest of the value (a closure's
                        // arguments, a stray word), which the value's reading below reports.
                        [TokenTree::Ident(key), TokenTree::Punct(eq), ..] if prefetched && eq.as_char() == '=' => {
                            return err(
                                key.span(),
                                "a handler (get = show), no_store, gives(..), unstaged, patches or without(..) is named in a #[corten::routes] module; a route outside one is only its path, #[route(\"/..\")]",
                            );
                        }
                        [TokenTree::Ident(i)] | [TokenTree::Ident(i), TokenTree::Group(_)]
                            if prefetched
                                && ["no_store", "gives", "unstaged", "patches", "without"].contains(&i.to_string().as_str()) =>
                        {
                            return err(
                                i.span(),
                                "a handler (get = show), no_store, gives(..), unstaged, patches or without(..) is named in a #[corten::routes] module; a route outside one is only its path, #[route(\"/..\")]",
                            );
                        }
                        _ if prefetched => {}
                        [other, ..] => {
                            return err(
                                other.span(),
                                "a handler (get = show), no_store, gives(..), unstaged, patches or without(..) is named in a #[corten::routes] module; a route outside one is only its path, #[route(\"/..\")]",
                            );
                        }
                    }
                }
            }
        }
    }
    if let Some(f) = fields.iter().find(|f| is_read_only(f)) {
        return err(
            f.ident.span(),
            format!(
                "{} is #[route(read_only)], which only a FromQuery set's Read has: a route writes each of its own names, so read an older name in a #[route(query)] set's Read",
                f.name
            ),
        );
    }
    let (attrs, prefetch, patches, actions, data) = route_prefetch(&item.attrs, item.name.span())?;
    let item = Item { attrs, ..item };
    let Some((path, span)) = item.attr_string("route")? else {
        return err(
            item.name.span(),
            "Route needs the path: #[route(\"/items/{id}\")], or #[route(query)] for parameters routes share",
        );
    };
    let segments = parse_path(&path).map_err(|message| (span, message))?;
    for segment in &segments {
        if let Segment::Param(name) | Segment::Rest(name) = segment {
            match fields.iter().find(|f| f.name == *name) {
                None => return err(span, format!("the path has {{{name}}} but {} has no field {name}", item.name)),
                Some(f) if f.attrs.iter().any(is_route_query) => {
                    return err(
                        f.ident.span(),
                        format!("{name} is #[route(query)], so it is query parameters, not {{{name}}} in the path"),
                    );
                }
                Some(f) if route_prefix(f)?.is_some() => {
                    return err(
                        f.ident.span(),
                        format!("{name} is #[route(prefix = ..)], so it is query parameters, not {{{name}}} in the path"),
                    );
                }
                Some(f) if f.key != f.name => {
                    return err(
                        f.ident.span(),
                        format!(
                            "serde reads {name} as {:?}, but the path names it {{{name}}}: rename it #[serde(rename = \"{name}\")] or name the path's parameter {{{}}}",
                            f.key, f.key
                        ),
                    );
                }
                Some(_) => {}
            }
        }
    }
    let mut body = TokenStream::new();
    // A path that starts with a `{*rest}` could write `//host/..` for a value starting with `/`,
    // which a browser reads as another site, so its href is checked once to start with exactly one
    // `/`. (A first `{name}` writes a `/` as `%2F`, and refuses an empty value as it writes it.)
    let first = matches!(segments.first(), Some(Segment::Static(s)) if s == "/");
    let leading = first && matches!(segments.get(1), Some(Segment::Rest(_)));
    if leading {
        body.extend(q("let __corten_at = __OUT.len();", &[]));
    }
    let mut text = String::new();
    let flush = |text: &mut String, body: &mut TokenStream| {
        if !text.is_empty() {
            body.extend(q("__OUT.push_str(__A0);", &[string(text).into()]));
            text.clear();
        }
    };
    for (n, segment) in segments.iter().enumerate() {
        match segment {
            Segment::Static(s) => text.push_str(s),
            Segment::Param(name) | Segment::Rest(name) => {
                flush(&mut text, &mut body);
                let field = fields.iter().find(|f| f.name == *name).expect("checked above");
                // Which values the path can carry there (docs/design.md#limit-path-values).
                let place = match (segment, segments.get(n + 1)) {
                    (Segment::Rest(_), _) => "REST",
                    (_, Some(Segment::Static(next))) if !next.starts_with('/') => "TEXT",
                    _ => "WHOLE",
                };
                // The route is named by its module path (`shop::url::Item`), so two routes of one
                // name in two modules are logged apart when a value is refused.
                body.extend(q(
                    &format!(
                        "(&::corten::route::__private::Segment(&self.__A0)).__segment(&::corten::route::__private::Param::<{{ ::corten::route::__private::place::{place} }}> {{ route: ::core::concat!(::core::module_path!(), \"::\", __A1), field: __A2 }}, __OUT);"
                    ),
                    &[
                        proc_macro::TokenTree::Ident(field.ident.clone()).into(),
                        string(&item.name.to_string()).into(),
                        string(name).into(),
                    ],
                ));
            }
        }
    }
    flush(&mut text, &mut body);
    if leading {
        body.extend(q(
            "if __OUT.as_bytes().get(__corten_at + 1) == ::std::option::Option::Some(&b'/') { ::corten::route::__private::one_slash(__OUT, __corten_at); }",
            &[],
        ));
    }
    let query: Vec<_> = fields
        .iter()
        .filter(|f| !segments.iter().any(|s| matches!(s, Segment::Param(n) | Segment::Rest(n) if *n == f.name)))
        .collect();
    if !query.is_empty() {
        body.extend(q("let mut __corten_first = true; let __corten_first = &mut __corten_first;", &[]));
        body.extend(query_writes(&query));
    }
    let mut keys_check = check_keys(&item, &query);
    // A route with actions: its addresses add `do`, which none of its own parameters may be.
    if actions && only_lifetimes(&item.impl_generics) {
        keys_check.extend(q("const _: () = ::corten::route::__private::check_action_key(&[__A0]);", &[query_keys(&query, true)]));
    }
    let (matched, suffixes) = suffixed(&path);
    // The path as written, when axum matches less of it (`{page}.xml` as `{page}`).
    let mut written =
        if suffixes.is_empty() { TokenStream::new() } else { q("const WRITTEN: &'static str = __A0;", &[string(&path).into()]) };
    if patches {
        written.extend(q("const PATCHES: bool = true;", &[]));
    }
    if data {
        written.extend(q("type Data = <Self as ::corten::route::__private::RouteData>::Data;", &[]));
    } else {
        written.extend(q("type Data = ::corten::route::NoData;", &[]));
    }
    let mut out = item.impl_block(
        "::corten::route::Route",
        q(
            "const PATH: &'static str = __A0;
            __A3
            #[inline]
            fn may_prefetch(&self) -> bool { __A2 }
            #[inline]
            #[allow(unused_variables)]
            fn write_href(&self, __OUT: &mut ::std::string::String, __corten_html: bool) {
                #[allow(unused_imports)]
                use ::corten::route::__private::{QueryOption as _, QueryValue as _, SegmentText as _, SegmentValue as _};
                __A1
            }",
            &[string(&matched).into(), body, prefetch, written],
        ),
    );
    out.extend(item.impl_block(
        "::corten::view::Render",
        q("fn render(&self, out: &mut ::std::string::String) { ::corten::route::Route::write_href(self, out, true) }", &[]),
    ));
    out.extend(item.impl_block(
        "::corten::view::AttrValue",
        q(
            "fn write_attr(&self, name: &str, out: &mut ::std::string::String) {
                out.push_str(name);
                out.push_str(\"=\\\"\");
                ::corten::route::Route::write_href(self, out, true);
                out.push('\"');
                ::corten::route::no_prefetch(name, ::corten::route::Route::may_prefetch(self), out);
            }",
            &[],
        ),
    ));
    out.extend(keys_check);
    out.extend(from_url(&item, &fields, &segments, &suffixes)?);
    out.extend(item.impl_block(
        "::std::fmt::Display",
        q(
            "fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&::corten::route::Route::href(self))
            }",
            &[],
        ),
    ));
    Ok(out)
}

/// `FromUrl`, for `corten::Params`: the struct's fields, owned (`__ItemParams`), read back from a
/// request. Only for a struct with fields and no type parameters whose fields are each owned or a
/// reference (`&'a str`, `&'a [T]`, `&'a T`); for another, `Params` does not compile and says so.
fn from_url(item: &Item, fields: &[Field], segments: &[Segment], suffixes: &[(String, String)]) -> Result<TokenStream, Error> {
    if !only_lifetimes(&item.impl_generics) {
        return Ok(TokenStream::new());
    }
    let tool = item.attrs.iter().any(is_route_tool);
    eprintln!(
        "route tool marker {} = {tool}: {:?}",
        item.name,
        item.attrs.iter().map(|attr| attr.stream().to_string()).collect::<Vec<_>>()
    );
    if fields.is_empty() && !tool {
        let path = item.attr_string("route")?.map(|(path, _)| path).unwrap_or_else(|| "/".into());
        return Ok(q(
            "#[automatically_derived]
            impl __A0 ::corten::route::FromUrl for __A1 __A2 __A3 {
                type Params = ();
                type Path = ();
                fn __read(_: (), _: &str) -> ::core::result::Result<Self::Params, ::corten::form::FormError> { Ok(()) }
            }",
            &[
                with_lifetime(&item.impl_generics),
                TokenTree::Ident(item.name.clone()).into(),
                item.type_generics.clone(),
                item.where_clause.clone(),
                string(&path).into(),
            ],
        ));
    }
    // A field that borrows another way (a borrowed query set, `&'a mut T`) has no owned form: its
    // route still builds links, and `Params` of it does not compile, naming the field's type.
    let mut types = Vec::new();
    let mut borrowed = Vec::new();
    for field in fields {
        match owned(&field.ty) {
            Some(ty) => types.push(ty),
            None => borrowed.push(field),
        }
    }
    let unfollowed = unfollowed_serde(&item.attrs, fields)?;
    if !borrowed.is_empty() || unfollowed.is_some() {
        let mut bounds = TokenStream::new();
        for field in borrowed {
            let ty: TokenStream = field.ty.iter().cloned().collect();
            bounds.extend(q("::corten::route::__private::Later<'__corten, __A0>: ::corten::route::__private::Owned,", &[ty]));
        }
        if let Some(key) = unfollowed {
            let key = Ident::new(&key, Span::call_site());
            bounds.extend(q("::corten::route::__private::Later<'__corten, ::corten::route::__private::serde_key::__A0>: ::corten::route::__private::Followed,", &[TokenTree::Ident(key).into()]));
        }
        return Ok(q(
            "#[automatically_derived]
            impl __A0 ::corten::route::FromUrl for __A1 __A2 __A3 {
                type Params = ::core::convert::Infallible;
                type Path = ();
                fn __read(_: (), _: &str) -> ::core::result::Result<Self::Params, ::corten::form::FormError> {
                    ::core::unreachable!()
                }
            }",
            &[
                with_lifetime(&item.impl_generics),
                TokenTree::Ident(item.name.clone()).into(),
                item.type_generics.clone(),
                with_bounds(&item.where_clause, bounds),
            ],
        ));
    }
    let name = item.name.to_string();
    let twin = Ident::new(&format!("__{}Params", name.strip_prefix("r#").unwrap_or(&name)), item.name.span());
    let mut body = TokenStream::new();
    for (field, ty) in fields.iter().zip(&types) {
        body.extend(field.vis.iter().cloned());
        body.extend([TokenTree::Ident(field.ident.clone())]);
        body.extend(q(":", &[]));
        body.extend(ty.clone());
        body.extend(q(",", &[]));
    }
    let mut out = q("#[doc(hidden)] #[allow(dead_code, non_camel_case_types)]", &[]);
    out.extend(item.vis.clone());
    out.extend(q("struct", &[]));
    out.extend([TokenTree::Ident(twin.clone()), TokenTree::Group(Group::new(Delimiter::Brace, body))]);

    // The path's parameters, in its order, as a tuple axum's `Path` reads.
    let in_path = |f: &Field| segments.iter().any(|s| matches!(s, Segment::Param(n) | Segment::Rest(n) if *n == f.name));
    let mut path_types = TokenStream::new();
    let mut path_names = TokenStream::new();
    for segment in segments {
        if let Segment::Param(name) | Segment::Rest(name) = segment {
            let at = fields.iter().position(|f| f.name == *name).expect("checked by expand");
            // A parameter followed by text is read as text, the text removed, then as its type.
            if suffixes.iter().any(|(n, _)| n == name) {
                path_types.extend(q("::std::string::String", &[]));
            } else {
                path_types.extend(types[at].clone());
            }
            path_types.extend(q(",", &[]));
            path_names.extend([TokenTree::Ident(fields[at].ident.clone())]);
            path_names.extend(q(",", &[]));
        }
    }
    let (path_type, path_pattern) = if path_names.is_empty() {
        (q("()", &[]), q("()", &[]))
    } else {
        (
            q("::corten::route::__private::InPath<(__A0)>", &[path_types]),
            q("::corten::route::__private::InPath((__A0))", &[path_names]),
        )
    };
    let mut reads = TokenStream::new();
    let mut bounds = TokenStream::new();
    let mut query = Vec::new();
    for (field, ty) in fields.iter().zip(&types) {
        if let Some((_, suffix)) = suffixes.iter().find(|(n, _)| *n == field.name) {
            let ident = TokenTree::Ident(field.ident.clone());
            // Through `Later`, as a query field is: checked where `Params` is used.
            let later = q("::corten::route::__private::Later<'__corten, __A0>", std::slice::from_ref(ty));
            bounds.extend(q("__A0: ::corten::route::__private::Unsuffixed<T = __A1>,", &[later.clone(), ty.clone()]));
            reads.extend(q(
                "__A0: <__A1 as ::corten::route::__private::Unsuffixed>::unsuffixed(&__A0, __A2)?,",
                &[ident.into(), later, string(suffix).into()],
            ));
        } else if in_path(field) {
            reads.extend([TokenTree::Ident(field.ident.clone())]);
            reads.extend(q(",", &[]));
        } else {
            query.push((field, ty));
        }
    }
    query_reads(&query, &mut reads, &mut bounds)?;
    let make = q("::core::result::Result::Ok(__A0 { __A1 })", &[TokenTree::Ident(twin.clone()).into(), reads]);
    let read = if !query.is_empty() {
        q("::corten::route::__private::with_sorted_pairs(__query, |__pairs| __A0)", &[make])
    } else {
        q("let _ = __query; __A0", &[make])
    };
    let typed: Vec<(&Field, TokenStream)> = fields.iter().zip(&types).map(|(f, t)| (f, t.clone())).collect();
    let describe = describe_body(&typed, &in_path)?;
    let mut schema = TokenStream::new();
    let mut names = TokenStream::new();
    for field in fields {
        names.extend(q("__A0,", &[literal(&field.name)]));
    }
    let field_names = q("const __TOOL_FIELD_NAMES: &'static [&'static str] = &[__A0];", &[names]);
    let mut path = TokenStream::new();
    if tool {
        schema.extend(q(
        "fn __tool_schema() -> ::corten::json::schema::__private::JsonValue {
            #[allow(unused_imports)]
            use ::corten::route::__private::{Required as _, SchemaInner as _, SchemaOwn as _, SchemaText as _, SchemaWords as _};
            let mut __g = ::corten::json::schema::Generator::new();
            let mut __p = ::corten::json::schema::__private::JsonMap::new();
            let mut __r = ::std::vec::Vec::new();
            __A0
            let mut __o = ::corten::json::schema::__private::json!({ \"type\": \"object\", \"properties\": __p, \"additionalProperties\": false });
            if !__r.is_empty() { __o[\"required\"] = ::corten::json::schema::__private::JsonValue::Array(__r.into_iter().map(::corten::json::schema::__private::JsonValue::String).collect()); }
            let __defs = __g.definitions();
            if !__defs.is_empty() { __o[\"$defs\"] = ::corten::json::schema::__private::JsonValue::Object(__defs.into_iter().collect()); }
            __g.missing(::core::any::type_name::<Self::Params>());
            __o
        }",
        &[schema_body(fields, &types)?],
        ));
    }
    let path_body = q(
        "fn __tool_path(__args: &::corten::json::schema::__private::JsonValue, __body: &::corten::json::schema::__private::JsonValue) -> ::core::result::Result<::std::string::String, ::std::string::String> {
            let __object = __args.as_object().ok_or_else(|| \"route tool arguments are not an object\".to_owned())?;
            let __body_properties = __body.get(\"properties\").and_then(::corten::json::schema::__private::JsonValue::as_object).ok_or_else(|| \"route tool body schema is not an object\".to_owned())?;
            let mut __out = ::std::string::String::new();
            let mut __first = true;
            __A0
            __A1
            Ok(__out)
        }",
        &[tool_path_body(segments, fields)?, tool_query_body(segments, fields)?],
    );
    if tool {
        path.extend(path_body);
    }
    let field_names = if tool { field_names } else { TokenStream::new() };
    let generics = with_lifetime(&item.impl_generics);
    let where_clause = with_bounds(&item.where_clause, bounds);
    out.extend(q(
        "#[automatically_derived]
        impl __A4 ::corten::route::FromUrl for __A5 __A6 __A7 {
            type Params = __A0;
            type Path = __A1;
            #[inline]
            fn __read(__path: Self::Path, __query: &str) -> ::core::result::Result<__A0, ::corten::form::FormError> {
                let __A2 = __path;
                __A3
            }
            __A8
            __A9
            __A10
            __A11
        }",
        &[
            TokenTree::Ident(twin).into(),
            path_type,
            path_pattern,
            read,
            generics,
            TokenTree::Ident(item.name.clone()).into(),
            item.type_generics.clone(),
            where_clause,
            describe,
            schema,
            path,
            field_names,
        ],
    ));
    Ok(out)
}

/// The object schema of a route's owned `Params`, used as the URL half of a derived tool input.
fn schema_body(fields: &[Field], types: &[TokenStream]) -> Result<TokenStream, Error> {
    let mut body = TokenStream::new();
    for (field, ty) in fields.iter().zip(types) {
        body.extend(q(
            "__p.insert(__A0.to_owned(), ::corten::route::__private::__schema_value((&&&&::corten::route::__private::Probe::<__A1>::new()).__schema(), &mut __g));",
            &[string(&field.key).into(), ty.clone()],
        ));
        if serde_default(field)?.is_none() {
            body.extend(q(
                "if (&&::corten::route::__private::Probe::<__A0>::new()).__required() { __r.push(__A1.to_owned()); }",
                &[ty.clone(), string(&field.key).into()],
            ));
        }
    }
    Ok(body)
}

fn tool_path_body(segments: &[Segment], fields: &[Field]) -> Result<TokenStream, Error> {
    let mut body = TokenStream::new();
    for segment in segments {
        match segment {
            Segment::Static(text) => body.extend(q("__out.push_str(__A0);", &[string(text).into()])),
            Segment::Param(name) | Segment::Rest(name) => {
                let rest = matches!(segment, Segment::Rest(_));
                let field = fields
                    .iter()
                    .find(|field| field.name == *name)
                    .expect("route path fields are checked before FromUrl generation");
                body.extend(q(
                    "let __value = __object.get(__A0).ok_or_else(|| format!(\"missing route parameter {}\", __A0))?; let __value = ::corten::route::__private::__tool_value(__value)?; ::corten::route::__private::__tool_segment(&__value, __A1, &mut __out)?;",
                    &[string(&field.key).into(), TokenTree::Ident(Ident::new(if rest { "true" } else { "false" }, field.ident.span())).into()],
                ));
            }
        }
    }
    Ok(body)
}

fn tool_query_body(segments: &[Segment], fields: &[Field]) -> Result<TokenStream, Error> {
    let mut body = TokenStream::new();
    for field in fields {
        if segments.iter().any(|segment| matches!(segment, Segment::Param(name) | Segment::Rest(name) if *name == field.name)) {
            continue;
        }
        body.extend(q(
            "if !__body_properties.contains_key(__A0) { if let Some(__value) = __object.get(__A0) { ::corten::route::__private::__tool_query(&mut __out, &mut __first, __A0, __value)?; } }",
            &[string(&field.key).into()],
        ));
    }
    Ok(body)
}

/// Each query field read back from `__pairs` the way [`query_writes`] writes it (`name: value,`
/// into `reads`): by its key, a prefix field by its prefix, a `#[route(query)]` field as its set
/// reads itself. Each read is through a bound on `Later<'__corten, T>` (into `bounds`), which
/// names the impl's lifetime, so it is checked where `Params` is used: a link's field needs only
/// `Display`.
fn query_reads(fields: &[(&Field, &TokenStream)], reads: &mut TokenStream, bounds: &mut TokenStream) -> Result<(), Error> {
    for &(field, ty) in fields {
        let ident: TokenStream = TokenTree::Ident(field.ident.clone()).into();
        let later = q("::corten::route::__private::Later<'__corten, __A0>", std::slice::from_ref(ty));
        if field.attrs.iter().any(is_route_query) {
            bounds.extend(q("__A0: ::corten::route::__private::ReadQuery<'__corten>,", std::slice::from_ref(ty)));
            reads.extend(q(
                "__A0: <__A1 as ::corten::route::__private::ReadQuery<'__corten>>::read_query(__pairs)?,",
                &[ident, ty.clone()],
            ));
        } else if let Some((prefix, _)) = route_prefix(field)? {
            bounds.extend(q("__A0: ::corten::route::__private::Prefixed<T = __A1>,", &[later.clone(), ty.clone()]));
            reads.extend(q(
                "__A0: <__A1 as ::corten::route::__private::Prefixed>::prefixed(__pairs, __A2)?,",
                &[ident, later, string(&prefix).into()],
            ));
        } else {
            bounds.extend(q("__A0: ::corten::route::__private::Deserialized<T = __A1>,", &[later.clone(), ty.clone()]));
            let default = match serde_default(field)? {
                None => q("::core::option::Option::None", &[]),
                Some(None) => q("::core::option::Option::Some(::core::default::Default::default as fn() -> _)", &[]),
                Some(Some(path)) => q("::core::option::Option::Some(__A0 as fn() -> _)", &[path]),
            };
            reads.extend(q(
                "__A0: <__A1 as ::corten::route::__private::Deserialized>::field(__pairs, __A2, __A3)?,",
                &[ident, later, string(&field.key).into(), default],
            ));
        }
    }
    Ok(())
}

/// The body of `__describe` (`FromUrl`'s for a route, `ReadKeys`'s for a set): each path
/// parameter, query parameter, set and prefix family, described by its type (`types`, each
/// field's owned type where it has one) through `Probe`, so a type with a JSON Schema gives it
/// and any other is a miss the document names. Kept only with corten's `types` feature, so an
/// app without it compiles none of it.
fn describe_body(fields: &[(&Field, TokenStream)], in_path: &dyn Fn(&Field) -> bool) -> Result<TokenStream, Error> {
    let mut body = q(
        "#[allow(unused_imports)]
        use ::corten::route::__private::{LeftOut as _, Required as _, SchemaInner as _, SchemaOwn as _, SchemaText as _, SchemaWords as _};",
        &[],
    );
    for (field, ty) in fields {
        let probe = q("(&&::corten::route::__private::Probe::<__A0>::new())", std::slice::from_ref(ty));
        let schema = q("(&&&&::corten::route::__private::Probe::<__A0>::new()).__schema()", std::slice::from_ref(ty));
        if in_path(field) {
            body.extend(q("__d.path(__A0, __A1);", &[string(&field.name).into(), schema]));
        } else if field.attrs.iter().any(is_route_query) {
            body.extend(q("<__A0 as ::corten::route::__private::ReadKeys>::__describe(__d);", std::slice::from_ref(ty)));
        } else if let Some((prefix, _)) = route_prefix(field)? {
            body.extend(q("__d.prefix(__A0);", &[string(&prefix).into()]));
        } else {
            let required = if serde_default(field)?.is_some() {
                q("false", &[])
            } else {
                q("__A0.__required()", std::slice::from_ref(&probe))
            };
            body.extend(q("__d.query(__A0, __A1, __A2);", &[string(&field.key).into(), required, schema]));
        }
    }
    Ok(q(
        "::corten::__if_types! {
            #[inline]
            fn __describe(__d: &mut ::corten::route::__private::Parameters) { __A0 }
        }",
        &[body],
    ))
}

/// `ReadQuery` for a `#[route(query)]` set, so `Params` of a route that includes it reads its
/// fields as a route reads its own. Only for a set with no lifetime parameters, so its fields own
/// their values; `Params` of a route with another set does not compile, and with a serde key the
/// reader does not follow names the key, as on a route (a container `#[serde(default)]` too: a
/// link of the set's default writes none of what that default fills, so it could not be read back).
fn read_query(item: &Item, fields: &[Field]) -> Result<TokenStream, Error> {
    if item.impl_generics.clone().into_iter().any(|t| is_punct(Some(&t), '\'')) {
        return Ok(TokenStream::new());
    }
    let types: Vec<TokenStream> = fields.iter().map(|f| f.ty.iter().cloned().collect()).collect();
    let mut bounds = TokenStream::new();
    let body = if let Some(key) = unfollowed_serde(&item.attrs, fields)? {
        let key = Ident::new(&key, Span::call_site());
        bounds.extend(q(
            "::corten::route::__private::Later<'__corten, ::corten::route::__private::serde_key::__A0>: ::corten::route::__private::Followed,",
            &[TokenTree::Ident(key).into()],
        ));
        q("::core::unreachable!()", &[])
    } else {
        let mut reads = TokenStream::new();
        let query: Vec<_> = fields.iter().zip(&types).collect();
        query_reads(&query, &mut reads, &mut bounds)?;
        q("::core::result::Result::Ok(Self { __A0 })", &[reads])
    };
    Ok(q(
        "#[automatically_derived]
        impl __A0 ::corten::route::__private::ReadQuery<'__corten> for __A1 __A2 __A3 {
            #[inline]
            #[allow(unused_variables)]
            fn read_query(__pairs: &[::corten::route::__private::Pair<'_>]) -> ::core::result::Result<Self, ::corten::form::FormError> {
                __A4
            }
        }",
        &[
            with_lifetime(&item.impl_generics),
            TokenTree::Ident(item.name.clone()).into(),
            item.type_generics.clone(),
            with_bounds(&item.where_clause, bounds),
            body,
        ],
    ))
}

/// Each query field's name as `Key`s: its key, its prefix, or its set's names (with each lifetime
/// `'static` when `statics`, for a check outside the struct's impls).
fn query_keys(fields: &[&Field], statics: bool) -> TokenStream {
    let mut keys = TokenStream::new();
    for field in fields {
        if field.attrs.iter().any(is_route_query) {
            let ty: TokenStream = if statics { static_lifetimes(&field.ty) } else { field.ty.iter().cloned().collect() };
            keys.extend(q(
                "::corten::route::__private::Key::Set(<__A0 as ::corten::route::__private::ReadKeys>::__KEYS),",
                &[ty],
            ));
        } else if let Ok(Some((prefix, _))) = route_prefix(field) {
            keys.extend(q("::corten::route::__private::Key::Prefix(__A0),", &[string(&prefix).into()]));
        } else if is_read_only(field) {
            keys.extend(q("::corten::route::__private::Key::ReadOnly(__A0),", &[string(&field.key).into()]));
        } else {
            keys.extend(q("::corten::route::__private::Key::Name(__A0),", &[string(&field.key).into()]));
        }
    }
    keys
}

/// A compile-time check that a struct's query names and its sets' could not be read back as each
/// other's (`check_prefixes` sees one struct's own). Only where it includes a set, and has no type
/// parameters to name it by.
fn check_keys(item: &Item, query: &[&Field]) -> TokenStream {
    if !query.iter().any(|f| f.attrs.iter().any(is_route_query)) || !only_lifetimes(&item.impl_generics) {
        return TokenStream::new();
    }
    q("const _: () = ::corten::route::__private::check_keys(&[__A0]);", &[query_keys(query, true)])
}

/// A type with each lifetime `'static`.
fn static_lifetimes(ty: &[TokenTree]) -> TokenStream {
    let mut out = TokenStream::new();
    let mut i = 0;
    while i < ty.len() {
        match &ty[i] {
            TokenTree::Punct(p) if p.as_char() == '\'' && matches!(ty.get(i + 1), Some(TokenTree::Ident(_))) => {
                out.extend(q("'static", &[]));
                i += 2;
                continue;
            }
            TokenTree::Group(g) => {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let mut group = Group::new(g.delimiter(), static_lifetimes(&inner));
                group.set_span(g.span());
                out.extend([TokenTree::Group(group)]);
            }
            other => out.extend([other.clone()]),
        }
        i += 1;
    }
    out
}

/// The struct's own where-clause with `bounds` added.
fn with_bounds(where_clause: &TokenStream, bounds: TokenStream) -> TokenStream {
    let mut out = where_clause.clone();
    if bounds.is_empty() {
        return out;
    }
    if out.is_empty() {
        out.extend(q("where", &[]));
    } else if !matches!(out.clone().into_iter().last(), Some(TokenTree::Punct(p)) if p.as_char() == ',') {
        out.extend(q(",", &[]));
    }
    out.extend(bounds);
    out
}

/// `impl<'__corten, 'a>`: the impl's generics with the lifetime its deferred bounds name.
fn with_lifetime(generics: &TokenStream) -> TokenStream {
    let mut tokens: Vec<TokenTree> = generics.clone().into_iter().collect();
    let lifetime = q("'__corten", &[]);
    if tokens.is_empty() {
        return q("<__A0>", &[lifetime]);
    }
    tokens.splice(1..1, q("__A0,", &[lifetime]));
    tokens.into_iter().collect()
}

/// `<'a, 'b>` or nothing: generics a route's owned twin can leave out.
fn only_lifetimes(generics: &TokenStream) -> bool {
    let tokens: Vec<TokenTree> = generics.clone().into_iter().collect();
    let Some((TokenTree::Punct(open), inner)) = tokens.split_first() else { return true };
    if open.as_char() != '<' {
        return false;
    }
    let inner = &inner[..inner.len().saturating_sub(1)];
    inner.split(|t| is_punct(Some(t), ',')).all(|param| param.is_empty() || is_punct(param.first(), '\''))
}

/// A field's type with each borrow owned: `&'a str` and `Cow<'a, str>` are `String`, `&'a [T]`
/// and `Cow<'a, [T]>` `Vec<T>`, any other `&'a T` is `T` (read, not cloned) and `Cow<'a, T>` its
/// owned form. `None` for a type that borrows another way (`&'a mut T`, `ItemQuery<'a>`).
fn owned(ty: &[TokenTree]) -> Option<TokenStream> {
    let mut out = TokenStream::new();
    let mut i = 0;
    while i < ty.len() {
        match &ty[i] {
            TokenTree::Punct(p) if p.as_char() == '&' => {
                if !is_punct(ty.get(i + 1), '\'') || !matches!(ty.get(i + 2), Some(TokenTree::Ident(_))) {
                    return None;
                }
                let start = i + 3;
                let mut end = start;
                let mut depth = 0;
                while let Some(token) = ty.get(end) {
                    if let TokenTree::Punct(p) = token {
                        match p.as_char() {
                            '<' => depth += 1,
                            '>' | ',' if depth == 0 => break,
                            '>' => depth -= 1,
                            _ => {}
                        }
                    }
                    end += 1;
                }
                let referent = &ty[start..end];
                if referent
                    .iter()
                    .any(|t| matches!(t, TokenTree::Ident(id) if ["dyn", "impl", "mut"].contains(&id.to_string().as_str())))
                {
                    return None;
                }
                out.extend(match referent {
                    [TokenTree::Ident(id)] if id.to_string() == "str" => q("::std::string::String", &[]),
                    [TokenTree::Group(g)] if g.delimiter() == Delimiter::Bracket => {
                        let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                        q("::std::vec::Vec<__A0>", &[owned(&inner)?])
                    }
                    _ => owned(referent)?,
                });
                i = end;
            }
            // `Cow<'a, X>`, by any path ending in `Cow`.
            TokenTree::Ident(id) if id.to_string() == "Cow" && is_punct(ty.get(i + 1), '<') && is_punct(ty.get(i + 2), '\'') => {
                if !is_punct(ty.get(i + 4), ',') {
                    return None;
                }
                let start = i + 5;
                let mut end = start;
                let mut depth = 0;
                while let Some(token) = ty.get(end) {
                    if let TokenTree::Punct(p) = token {
                        match p.as_char() {
                            '<' => depth += 1,
                            '>' if depth == 0 => break,
                            '>' => depth -= 1,
                            _ => {}
                        }
                    }
                    end += 1;
                }
                // The path before `Cow` (`std::borrow::`) names nothing once it is owned.
                let mut kept: Vec<TokenTree> = out.into_iter().collect();
                let mut after_colon = false;
                loop {
                    match kept.last() {
                        Some(TokenTree::Punct(p)) if p.as_char() == ':' => after_colon = true,
                        Some(TokenTree::Ident(_)) if after_colon => after_colon = false,
                        _ => break,
                    }
                    kept.pop();
                }
                out = kept.into_iter().collect();
                let referent = &ty[start..end];
                out.extend(match referent {
                    [TokenTree::Ident(id)] if id.to_string() == "str" => q("::std::string::String", &[]),
                    [TokenTree::Group(g)] if g.delimiter() == Delimiter::Bracket => {
                        let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                        q("::std::vec::Vec<__A0>", &[owned(&inner)?])
                    }
                    _ => q("<__A0 as ::std::borrow::ToOwned>::Owned", &[owned(referent)?]),
                });
                i = end + 1;
            }
            TokenTree::Punct(p) if p.as_char() == '\'' => return None,
            TokenTree::Group(g) => {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let mut group = Group::new(g.delimiter(), owned(&inner)?);
                group.set_span(g.span());
                out.extend([TokenTree::Group(group)]);
                i += 1;
            }
            other => {
                out.extend([other.clone()]);
                i += 1;
            }
        }
    }
    Some(out)
}

/// The first serde key a route's reader does not follow: `Params` reads the parameters itself,
/// by the names links write, so a key that would change how serde reads one makes `Params` of the
/// route not compile, rather than read differently.
fn unfollowed_serde(attrs: &[Group], fields: &[Field]) -> Result<Option<String>, Error> {
    const FIELD: &[&str] = &["alias", "deserialize_with", "with", "flatten", "skip", "skip_deserializing", "borrow"];
    const CONTAINER: &[&str] = &["default", "deny_unknown_fields", "from", "try_from", "transparent"];
    for attr in attrs {
        for (key, _) in crate::serde_args(attr).map_err(|m| (attr.span(), m))? {
            if CONTAINER.contains(&key.as_str()) {
                return Ok(Some(key));
            }
        }
    }
    for field in fields {
        for attr in &field.attrs {
            for (key, _) in crate::serde_args(attr).map_err(|m| (attr.span(), m))? {
                if FIELD.contains(&key.as_str()) {
                    return Ok(Some(key));
                }
            }
        }
    }
    Ok(None)
}

/// `#[serde(default)]` (`Some(None)`) or `#[serde(default = "path")]` (`Some(Some(path))`).
fn serde_default(field: &Field) -> Result<Option<Option<TokenStream>>, Error> {
    for attr in &field.attrs {
        for (key, value) in crate::serde_args(attr).map_err(|m| (attr.span(), m))? {
            if key == "default" {
                return match value {
                    None => Ok(Some(None)),
                    Some(path) => match path.parse::<TokenStream>() {
                        Ok(path) => Ok(Some(Some(path))),
                        Err(_) => err(attr.span(), format!("#[serde(default = {path:?})] is not a path")),
                    },
                };
            }
        }
    }
    Ok(None)
}

/// Each field's query key: the name serde reads it by, with the struct's `rename_all` and the
/// field's `rename` applied (a field's `skip` is not a parameter; it is left as it is).
fn serde_names(attrs: &[proc_macro::Group], fields: &mut [Field]) -> Result<(), Error> {
    let mut rule = None;
    for attr in attrs {
        for (key, value) in crate::serde_args(attr).map_err(|m| (attr.span(), m))? {
            if key == "rename_all" {
                let Some(value) = value else {
                    return err(attr.span(), "use rename_all = \"camelCase\"; rename_all(deserialize = ..) is not supported");
                };
                rule = Some(value);
            }
        }
    }
    for field in fields {
        let mut rename = None;
        for attr in &field.attrs {
            for (key, value) in crate::serde_args(attr).map_err(|m| (attr.span(), m))? {
                if key == "rename" {
                    let Some(value) = value else {
                        return err(attr.span(), "use rename = \"priceMin\"; rename(deserialize = ..) is not supported");
                    };
                    rename = Some(value);
                }
            }
        }
        field.key = match (rename, &rule) {
            (Some(name), _) => name,
            (None, Some(rule)) => crate::apply_rule(&field.name, rule).map_err(|m| (field.ident.span(), m))?,
            (None, None) => field.name.clone(),
        };
        // Written into links as it is.
        if field.key.is_empty() || !field.key.chars().all(|c| c.is_ascii_alphanumeric() || "-._~".contains(c)) {
            return err(
                field.ident.span(),
                format!("a query parameter's name is letters, digits and -._~, which a URL writes as they are: {:?}", field.key),
            );
        }
    }
    Ok(())
}

/// `#[route(read_only)]`: a query parameter read and never written (an older name of one a
/// link now writes another way, kept so addresses shared before the rename still read).
fn is_read_only(field: &Field) -> bool {
    field.attrs.iter().any(|attr| {
        let tokens: Vec<proc_macro::TokenTree> = attr.stream().into_iter().collect();
        matches!(tokens.as_slice(), [proc_macro::TokenTree::Ident(name), proc_macro::TokenTree::Group(args)]
            if name.to_string() == "route" && args.stream().to_string().trim() == "read_only")
    })
}

/// `#[route(query)]`.
fn is_route_query(attr: &proc_macro::Group) -> bool {
    let tokens: Vec<proc_macro::TokenTree> = attr.stream().into_iter().collect();
    matches!(tokens.as_slice(), [proc_macro::TokenTree::Ident(name), proc_macro::TokenTree::Group(args)]
        if name.to_string() == "route" && args.stream().to_string().trim() == "query")
}

/// `#[route("/..", __tool)]`: the routes macro marks a route that needs the MCP-only URL helpers.
fn is_route_tool(attr: &proc_macro::Group) -> bool {
    let tokens: Vec<proc_macro::TokenTree> = attr.stream().into_iter().collect();
    let [proc_macro::TokenTree::Ident(name), proc_macro::TokenTree::Group(args)] = tokens.as_slice() else { return false };
    name.to_string() == "route"
        && args.stream().into_iter().any(|token| matches!(token, proc_macro::TokenTree::Ident(id) if id.to_string() == "__tool"))
}

/// `#[route("/..", prefetch = false)]` or `prefetch = costly` (a function of the route): the
/// attributes with the route's cut to its path, the body of `Route::may_prefetch` (`true`
/// unless it says otherwise), whether `#[corten::routes]` said the route says `patches`
/// (`"/..", __patches`, right after the path), for `Route::PATCHES`, whether it said the route
/// has actions (`__actions`, after it), whose `do` its query parameters may not be, and whether
/// it said the route's screen answers data (`__data`, after those), for `Route::Data`, which
/// reads the type from the `RouteData` impl the routes module writes where the type is in scope.
fn route_prefetch(attrs: &[Group], span: Span) -> Result<(Vec<Group>, TokenStream, bool, bool, bool), Error> {
    let mut prefetch: TokenStream = TokenTree::Ident(Ident::new("true", span)).into();
    let mut patches = false;
    let mut actions = false;
    let mut data = false;
    let mut out = Vec::with_capacity(attrs.len());
    for attr in attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        let (Some(TokenTree::Ident(name)), Some(TokenTree::Group(args))) = (tokens.first(), tokens.get(1)) else {
            out.push(attr.clone());
            continue;
        };
        let mut inner: Vec<TokenTree> = args.stream().into_iter().collect();
        if name.to_string() != "route" || !matches!(inner.first(), Some(TokenTree::Literal(_))) || inner.len() == 1 {
            out.push(attr.clone());
            continue;
        }
        while let [TokenTree::Punct(comma), TokenTree::Ident(marker), ..] = &inner[1..] {
            if comma.as_char() != ',' {
                break;
            }
            match marker.to_string().as_str() {
                "__patches" => patches = true,
                "__actions" => actions = true,
                "__data" => data = true,
                "__tool" => {}
                _ => break,
            }
            inner.drain(1..3);
        }
        match &inner[1..] {
            [] => {}
            [TokenTree::Punct(comma), key, TokenTree::Punct(eq), value @ ..]
                if comma.as_char() == ',' && is_ident(Some(key), "prefetch") && eq.as_char() == '=' =>
            {
                // A trailing comma is the attribute's, not the value's.
                let value = match value {
                    [value @ .., TokenTree::Punct(p)] if p.as_char() == ',' => value,
                    value => value,
                };
                match value {
                    [TokenTree::Ident(word)] if word.to_string() == "false" => {
                        prefetch = TokenTree::Ident(Ident::new("false", word.span())).into();
                    }
                    [TokenTree::Ident(word)] if word.to_string() == "true" => {
                        return err(
                            word.span(),
                            "a route is prefetched unless it says otherwise: leave prefetch = true out",
                        )
                    }
                    // A function of the route, `fn(&Route) -> bool`: true where the runtime may
                    // fetch that URL ahead of a click.
                    path if crate::routes::is_path(path) => {
                        prefetch = crate::routes::prefetch_call(path.iter().cloned().collect());
                    }
                    // A value then something else (`prefetch = false, get`): the something else is
                    // what is wrong. A closure's commas are its own.
                    _ if value_then_more(value).is_some() => {
                        let at = value_then_more(value).unwrap();
                        // With nothing after the value's comma but another (`prefetch = false,,`), the
                        // caret is on the comma after the value.
                        let at = if at + 1 < value.len() { at + 1 } else { at };
                        return err(
                            value[at].span(),
                            "after the path a route takes only prefetch: #[route(\"/reports\", prefetch = false)]",
                        );
                    }
                    _ => return err(
                        value.first().map_or(key.span(), TokenTree::span),
                        "prefetch takes false, or a function of the route that says which URLs may be fetched ahead of a click: prefetch = false, or prefetch = cheap with fn cheap(at: &Export) -> bool",
                    ),
                }
            }
            [TokenTree::Punct(comma), key, ..] if comma.as_char() == ',' && is_ident(Some(key), "prefetch") => {
                return err(key.span(), "prefetch takes a value: prefetch = false, or prefetch = cheap");
            }
            _ => {
                return err(
                    inner[1].span(),
                    "after the path a route takes only prefetch: #[route(\"/reports\", prefetch = false)]",
                )
            }
        }
        let mut path = Group::new(Delimiter::Parenthesis, inner[..1].iter().cloned().collect());
        path.set_span(args.span());
        let mut cut =
            Group::new(Delimiter::Bracket, [TokenTree::Ident(name.clone()), TokenTree::Group(path)].into_iter().collect());
        cut.set_span(attr.span());
        out.push(cut);
    }
    Ok((out, prefetch, patches, actions, data))
}

/// Where a `prefetch` value that is whole (`false`, `true` or a function's path) is followed by
/// more after a comma (`prefetch = false, get`): that comma's index. A closure's or a generic
/// path's commas are its own, so a value they cut is not whole.
fn value_then_more(value: &[TokenTree]) -> Option<usize> {
    let at = value.iter().position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ','))?;
    let whole = match &value[..at] {
        [TokenTree::Ident(word)] if word.to_string() == "false" || word.to_string() == "true" => true,
        path => crate::routes::is_path(path),
    };
    whole.then_some(at)
}

/// `#[route(prefix = "dim.")]`: the prefix and its span.
fn route_prefix(field: &Field) -> Result<Option<(String, Span)>, Error> {
    for attr in &field.attrs {
        let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
        let [route, TokenTree::Group(args)] = tokens.as_slice() else { continue };
        if !is_ident(Some(route), "route") || args.delimiter() != Delimiter::Parenthesis {
            continue;
        }
        let args: Vec<TokenTree> = args.stream().into_iter().collect();
        if !is_ident(args.first(), "prefix") {
            continue;
        }
        let literal = match args.as_slice() {
            [_, eq, TokenTree::Literal(literal)] if is_punct(Some(eq), '=') => literal,
            _ => return err(attr.span(), "expected #[route(prefix = \"dim.\")]"),
        };
        let Some(prefix) = string_value(literal) else { return err(literal.span(), "expected a string") };
        return Ok(Some((prefix, literal.span())));
    }
    Ok(None)
}

/// Each prefix is written as it is, so it has only characters a query key keeps (letters, digits,
/// `-._~`), and names no other parameter: reading `dim.x` back, a parameter `dimmed` beside a
/// prefix `dim` would be one of the family, and so would every key of a longer prefix.
fn check_prefixes(fields: &[Field]) -> Result<(), Error> {
    let mut prefixes = Vec::new();
    for field in fields {
        // A misspelt argument (`read_onyl`) would leave the field a name links write.
        for attr in &field.attrs {
            // So would `#[route]` or `#[route = ".."]`, which name no argument.
            let tokens: Vec<TokenTree> = attr.stream().into_iter().collect();
            if !is_ident(tokens.first(), "route") {
                continue;
            }
            let known = match tokens.as_slice() {
                [_, TokenTree::Group(args)] if args.delimiter() == proc_macro::Delimiter::Parenthesis => {
                    let first = args.stream().into_iter().next();
                    ["query", "read_only"].contains(&args.stream().to_string().trim()) || is_ident(first.as_ref(), "prefix")
                }
                _ => false,
            };
            if !known {
                return err(attr.span(), "a field's #[route(..)] is query, read_only or prefix = \"..\"");
            }
        }
        if is_read_only(field) && (field.attrs.iter().any(is_route_query) || route_prefix(field)?.is_some()) {
            return err(
                field.ident.span(),
                "#[route(read_only)] is one parameter's name: not a #[route(query)] set or a #[route(prefix = ..)] family",
            );
        }
        if let Some((prefix, span)) = route_prefix(field)? {
            if field.attrs.iter().any(is_route_query) {
                return err(span, "a field is #[route(query)] or #[route(prefix = ..)], not both");
            }
            if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_alphanumeric() || "-._~".contains(c)) {
                return err(span, format!("a prefix is letters, digits and -._~, which a URL writes as they are: {prefix:?}"));
            }
            prefixes.push((prefix, span, field.name.clone()));
        }
    }
    for (prefix, span, name) in &prefixes {
        for field in fields.iter().filter(|f| f.name != *name) {
            let other = match route_prefix(field)? {
                Some((other, _)) => other,
                None if field.attrs.iter().any(is_route_query) => continue,
                None => field.key.clone(),
            };
            // Checked from both sides, so one prefix inside another is found from the shorter.
            if other.starts_with(prefix.as_str()) {
                return err(
                    *span,
                    format!(
                        "the prefix {prefix:?} of {name} and {other:?} of {} overlap: a parameter read back could be either's",
                        field.name
                    ),
                );
            }
        }
    }
    Ok(())
}

fn query_body(fields: &[Field]) -> TokenStream {
    query_writes(&fields.iter().collect::<Vec<_>>())
}

/// Each field as `key=value` (or, for a `#[route(query)]` field, the parameters it holds), with
/// `__corten_first: &mut bool` choosing `?` or `&`.
fn query_writes(fields: &[&Field]) -> TokenStream {
    let mut body = TokenStream::new();
    for field in fields {
        let ident: TokenStream = proc_macro::TokenTree::Ident(field.ident.clone()).into();
        if field.attrs.iter().any(is_route_query) {
            body.extend(q(
                "::corten::route::QueryParams::write_params(&self.__A0, __corten_first, __corten_html, __OUT);",
                &[ident],
            ));
        } else if let Ok(Some((prefix, _))) = route_prefix(field) {
            body.extend(q(
                "::corten::route::Pairs::write_pairs(&self.__A0, __A1, __corten_first, __corten_html, __OUT);",
                &[ident, string(&prefix).into()],
            ));
        } else {
            body.extend(q(
                "(&::corten::route::__private::Query(&self.__A0)).__query(__A1, __corten_first, __corten_html, __OUT);",
                &[ident, string(&format!("{}=", field.key)).into()],
            ));
        }
    }
    body
}

#[derive(Debug, PartialEq)]
pub enum Segment {
    Static(String),
    Param(String),
    /// `{*rest}`: the rest of the path, slashes included.
    Rest(String),
}

/// Characters a path may contain as written; they need no escaping in a URL or in HTML.
fn plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || "/-._~!$*+,;=:@".contains(c)
}

/// Splits an axum path into static text and parameters, checking it as axum would.
pub fn parse_path(path: &str) -> Result<Vec<Segment>, String> {
    if !path.starts_with('/') {
        return Err(format!("a route path starts with /: {path:?}"));
    }
    if path.starts_with("//") {
        return Err(format!("a route path starts with one /: {path:?} is read by a browser as another site's address"));
    }
    let mut segments = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let parts: Vec<&str> = path.split('/').collect();
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            push_static(&mut segments, "/");
        }
        // `{page}.xml`: a parameter, then text of the same segment (a file's extension).
        let (part, suffix) = match part.strip_prefix('{').and_then(|p| p.split_once('}')) {
            Some((inner, suffix)) if !suffix.is_empty() => {
                if inner.starts_with('*') {
                    return Err(format!("{{{inner}}} takes the rest of the path, so no text follows it: {part:?}"));
                }
                if let Some(c) = suffix.chars().find(|c| !plain(*c) || *c == '{' || *c == '}') {
                    return Err(format!(
                        "after {{{inner}}} comes text, {c:?} is not allowed in it: a parameter is a whole segment or followed by plain text, like /sitemap/{{page}}.xml"
                    ));
                }
                if suffix == "." || suffix == ".." {
                    return Err(format!(
                        "after {{{inner}}} comes {suffix:?}, which with a value of dots, or none, is a . or .. segment a browser resolves away: give the parameter text of its own, like /sitemap/{{page}}.xml"
                    ));
                }
                (&part[..inner.len() + 2], Some(suffix))
            }
            _ => (*part, None),
        };
        if let Some(inner) = part.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
            let (rest, name) = match inner.strip_prefix('*') {
                Some(name) => (true, name),
                None => (false, inner),
            };
            let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
                && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if !valid {
                return Err(format!("{{{inner}}} is not a parameter: use a field name like {{id}}"));
            }
            if rest && n + 1 != parts.len() {
                return Err(format!("{{*{name}}} takes the rest of the path, so it comes last"));
            }
            if names.iter().any(|m| m == name) {
                return Err(format!("{{{name}}} appears twice"));
            }
            names.push(name.to_string());
            segments.push(if rest { Segment::Rest(name.into()) } else { Segment::Param(name.into()) });
            if let Some(suffix) = suffix {
                push_static(&mut segments, suffix);
            }
        } else if part.contains(['{', '}']) {
            return Err(format!(
                "a parameter is a whole segment, or one followed by plain text: /items/{{id}} or /sitemap/{{page}}.xml, not {part:?}"
            ));
        } else if part == "." || part == ".." {
            return Err(format!(
                "{path:?} has a {part:?} segment, which a browser resolves away before it asks, so no link would reach the route: write the path it resolves to"
            ));
        } else if let Some(c) = part.chars().find(|c| !plain(*c)) {
            return Err(format!("{c:?} is not allowed in a route path; write the path as it is matched"));
        } else {
            push_static(&mut segments, part);
        }
    }
    Ok(segments)
}

/// The path axum matches (`/sitemap/{kind}/{page}`) and each parameter followed by text in its
/// segment, with that text (`("page", ".xml")`): axum's router has a parameter end at a `/`, so
/// the text is checked and removed when the request is read.
pub fn suffixed(path: &str) -> (String, Vec<(String, String)>) {
    let mut matched = Vec::new();
    let mut suffixes = Vec::new();
    for part in path.split('/') {
        match part.strip_prefix('{').and_then(|p| p.split_once('}')) {
            Some((name, suffix)) if !suffix.is_empty() => {
                matched.push(format!("{{{name}}}"));
                suffixes.push((name.to_string(), suffix.to_string()));
            }
            _ => matched.push(part.to_string()),
        }
    }
    (matched.join("/"), suffixes)
}

fn push_static(segments: &mut Vec<Segment>, text: &str) {
    match segments.last_mut() {
        Some(Segment::Static(s)) => s.push_str(text),
        _ => segments.push(Segment::Static(text.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_split_into_text_and_parameters() {
        assert_eq!(parse_path("/").unwrap(), vec![Segment::Static("/".into())]);
        assert_eq!(
            parse_path("/items/{id}/offers").unwrap(),
            vec![Segment::Static("/items/".into()), Segment::Param("id".into()), Segment::Static("/offers".into())]
        );
        assert_eq!(parse_path("/files/{*path}").unwrap()[1], Segment::Rest("path".into()));
        assert!(parse_path("items").is_err());
        assert!(parse_path("/items/item_{id}").is_err(), "text before a parameter");
        assert_eq!(
            parse_path("/sitemap/{page}.xml").unwrap(),
            vec![Segment::Static("/sitemap/".into()), Segment::Param("page".into()), Segment::Static(".xml".into())]
        );
        assert_eq!(
            suffixed("/sitemap/{kind}/{page}.xml"),
            ("/sitemap/{kind}/{page}".into(), vec![("page".into(), ".xml".into())])
        );
        assert_eq!(suffixed("/items/{id}"), ("/items/{id}".into(), vec![]));
        assert!(parse_path("/{*path}.xml").is_err(), "the rest of the path has nothing after it");
        assert!(parse_path("/{page}.{ext}").is_err(), "one parameter a segment");
        assert!(parse_path("/{page} x").is_err());
        assert!(parse_path("/{*path}/x").is_err());
        assert!(parse_path("//evil.example/{id}").is_err(), "a browser reads //.. as another site");
        assert!(parse_path("/{id}/{id}").is_err());
        assert!(parse_path("/a b").is_err());
        assert!(parse_path("/{Id}").is_err());
        // A browser resolves a `.` or `..` segment away, so no link would reach such a route.
        for dots in ["/a/..", "/./x", "/items/../{id}", "/files/{name}.", "/files/{name}.."] {
            assert!(parse_path(dots).is_err(), "{dots}");
        }
        for dotted in ["/.well-known/{x}", "/a/...", "/files/{name}...", "/files/{name}.x"] {
            assert!(parse_path(dotted).is_ok(), "{dotted}");
        }
    }
}
