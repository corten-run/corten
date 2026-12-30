//! `#[component]`: a function becomes a struct with one field per parameter, and a
//! `corten::view::Render` impl that runs the function body when the struct renders.
//!
//! With `css`, the component has a stylesheet next to it (see `crate::style`); with `js`, a script
//! of handlers (see `crate::script`); with `view`, a class scripts write its holes through (see
//! `crate::html::view_of`). Any of them gives it a constant with its name in the value
//! namespace, `OfferList: corten::Component`, which the app lists once in `App::components`.

use proc_macro::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};

use crate::{
    style::Css,
    tokens::{compile_error, err, is_ident, is_punct, literal, q, q_at, stream, Error},
};

/// `css` (the component's own `{name}.css`) or `css = path::Owner` (another component's, from
/// any module that can see it).
pub enum CssArg {
    Own(Span),
    /// `css = path::Owner`: the tokens before the owner (`super::screen::`, or none), the owner,
    /// and its stylesheet's path once the owner's module has given it (see `Css::items`).
    Of {
        path: TokenStream,
        owner: Ident,
        sheet: Option<String>,
    },
}

/// `js` (the component's own `{name}.js`) or `js = path::Owner` (another component's handlers).
pub enum JsArg {
    Own(Span),
    /// `js = path::Owner`: the tokens before the owner, and the owner.
    Of {
        path: TokenStream,
        owner: Ident,
    },
}

/// The declarations on `#[component(..)]`, independent of its handler calls.
#[derive(Default)]
pub struct Args {
    pub root: bool,
    pub css: Option<CssArg>,
    /// `js`: the handlers are the script next to the component, `{name}.js`; `js = Owner`:
    /// another component's, for a part of it.
    pub js: Option<JsArg>,
    /// `view`: scripts get a class with the component's holes, in `corten/views`.
    pub view: Option<Span>,
}

/// Parses `#[component]`, `#[component(css)]`, `#[component(css = Owner)]`, `#[component(js)]`,
/// `#[component(view)]` or several, comma-separated.
pub fn args(args: TokenStream) -> Result<Args, Error> {
    let usage = "#[component] takes root (one local root element), css (a stylesheet named after the component, next to it), css = OtherComponent or css = path::to::OtherComponent (its stylesheet, from another module of the crate), js (a script named after it), js = OtherComponent or js = path::to::OtherComponent (its handlers, for a part of it, from another module of the crate) and view (a class scripts write its holes through)";
    let mut out = Args::default();
    let mut sheet = None;
    for (i, part) in split(args, ',').into_iter().enumerate() {
        match part.as_slice() {
            [TokenTree::Ident(id)] if id.to_string() == "root" && !out.root => out.root = true,
            // `@ "/path/owner.css"`, first: put there by the owner's `__corten_sheet!`.
            [TokenTree::Punct(at), TokenTree::Literal(path)] if at.as_char() == '@' && i == 0 => {
                sheet = crate::tokens::string_value(path);
            }
            [TokenTree::Ident(css)] if css.to_string() == "css" && out.css.is_none() => out.css = Some(CssArg::Own(css.span())),
            [TokenTree::Ident(css), TokenTree::Punct(eq), path @ .., TokenTree::Ident(owner)]
                if css.to_string() == "css" && eq.as_char() == '=' && out.css.is_none() && owner_path(path) =>
            {
                out.css = Some(CssArg::Of { path: stream(path.iter().cloned()), owner: owner.clone(), sheet: None })
            }
            [TokenTree::Ident(js)] if js.to_string() == "js" && out.js.is_none() => out.js = Some(JsArg::Own(js.span())),
            [TokenTree::Ident(js), TokenTree::Punct(eq), path @ .., TokenTree::Ident(owner)]
                if js.to_string() == "js" && eq.as_char() == '=' && out.js.is_none() && owner_path(path) =>
            {
                out.js = Some(JsArg::Of { path: stream(path.iter().cloned()), owner: owner.clone() })
            }
            [TokenTree::Ident(view)] if view.to_string() == "view" && out.view.is_none() => out.view = Some(view.span()),
            [first, ..] => return err(first.span(), usage),
            [] => {}
        }
    }
    match (&mut out.css, sheet) {
        (Some(CssArg::Of { sheet: given, .. }), Some(path)) => *given = Some(path),
        (_, Some(_)) => return err(Span::call_site(), usage),
        _ => {}
    }
    Ok(out)
}

/// `__corten_js_Sheet`: the handlers of `Sheet`'s script, beside it, which `js = Sheet` uses.
fn js_module(owner: &Ident) -> Ident {
    Ident::new(&format!("__corten_js_{owner}"), owner.span())
}

/// A path to a component, without the component: nothing, or `a::b::`, `super::`, `crate::`.
fn owner_path(path: &[TokenTree]) -> bool {
    path.chunks(3).all(|part| match part {
        [TokenTree::Ident(_), TokenTree::Punct(a), TokenTree::Punct(b)] => a.as_char() == ':' && b.as_char() == ':',
        _ => false,
    })
}

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream, Error> {
    let tokens = args.clone();
    let args = self::args(args)?;
    // `css = path::Owner`: the owner's module knows where its stylesheet is, so it is asked, and
    // calls this attribute again with the path first. The module is the owner's, so Rust's own
    // visibility decides which components can share the sheet.
    if let Some(CssArg::Of { path, owner, sheet: None }) = &args.css {
        // The owner itself, imported so its visibility decides who may share its sheet, and a
        // missing one is reported by the name written. The module has the owner's span, so an
        // owner without a stylesheet is reported at its name.
        let mut owner_path = path.clone();
        owner_path.extend([TokenTree::Ident(owner.clone())]);
        let mut call = q("#[allow(unused_imports)] use __A0 as _;", &[owner_path]);
        let module = crate::style::module(owner);
        call.extend(path.clone());
        call.extend(q("__A0::__corten_sheet! { [__A1] __A2 }", &[TokenTree::Ident(module).into(), tokens, item]));
        return Ok(call);
    }
    build(item, args)
}

/// The struct, its `Render` impl and, for a component with a script or stylesheet, the constant
/// the app lists.
pub fn build(item: TokenStream, args: Args) -> Result<TokenStream, Error> {
    let what = "#[component]";
    let tokens: Vec<TokenTree> = item.into_iter().collect();
    let mut i = 0;
    let mut attrs = Vec::new();
    let mut vis = Vec::new();
    // Attributes and doc comments, then the visibility.
    loop {
        match tokens.get(i) {
            Some(TokenTree::Punct(p)) if p.as_char() == '#' => {
                attrs.extend(tokens[i..i + 2].iter().cloned());
                i += 2;
            }
            Some(TokenTree::Ident(id)) if id.to_string() == "pub" => {
                vis.push(tokens[i].clone());
                i += 1;
                if let Some(TokenTree::Group(g)) = tokens.get(i) {
                    if g.delimiter() == Delimiter::Parenthesis {
                        vis.push(tokens[i].clone());
                        i += 1;
                    }
                }
            }
            _ => break,
        }
    }
    let span = tokens.get(i).map_or(Span::call_site(), TokenTree::span);
    if !is_ident(tokens.get(i), "fn") {
        return err(span, format!("{what} goes on a function: {what} fn Card(title: &str) -> impl Render {{ html! {{ ... }} }}"));
    }
    i += 1;
    let name = match tokens.get(i) {
        Some(TokenTree::Ident(name)) => name.clone(),
        _ => return err(span, "expected the component's name"),
    };
    if !name.to_string().starts_with(|c: char| c.is_ascii_uppercase()) {
        return err(name.span(), "a component's name starts with an uppercase letter, so html! can tell <Card> from <div>");
    }
    i += 1;
    // Generics, kept as written for the struct; the impl needs the same list without defaults,
    // and the type needs only the parameter names.
    let mut generics: Vec<TokenTree> = Vec::new();
    if is_punct(tokens.get(i), '<') {
        let mut depth = 0;
        let mut previous_dash = false;
        loop {
            let Some(token) = tokens.get(i) else { return err(span, "unclosed generics") };
            i += 1;
            if let TokenTree::Punct(p) = token {
                match p.as_char() {
                    '<' => depth += 1,
                    '>' if !previous_dash => depth -= 1,
                    _ => {}
                }
                previous_dash = p.as_char() == '-' && p.spacing() == Spacing::Joint;
            } else {
                previous_dash = false;
            }
            generics.push(token.clone());
            if depth == 0 {
                break;
            }
        }
    }
    let params = match tokens.get(i) {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis => g.clone(),
        _ => return err(span, "expected the parameter list"),
    };
    i += 1;
    let mut where_clause = Vec::new();
    let mut in_where = false;
    // `-> impl Document`: a layout, which renders a whole document. `-> impl Patch`: markup a
    // `data-patch` answer can send, which must be a patch (see `corten::view::Patch`).
    let mut returns_doc = false;
    let mut returns_patch = false;
    // `-> impl ClassList`: a look, the classes it puts on an element the caller writes.
    let mut returns_classes = false;
    let body = loop {
        match tokens.get(i) {
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace && i + 1 == tokens.len() => break g.clone(),
            Some(TokenTree::Ident(id)) if id.to_string() == "where" => {
                in_where = true;
                where_clause.push(tokens[i].clone());
            }
            Some(token) if in_where => where_clause.push(token.clone()),
            Some(TokenTree::Ident(id)) if id.to_string() == "Document" => returns_doc = true,
            Some(TokenTree::Ident(id)) if id.to_string() == "Patch" => returns_patch = true,
            Some(TokenTree::Ident(id)) if id.to_string() == "ClassList" => returns_classes = true,
            Some(_) => {}
            None => return err(span, "expected the function body"),
        }
        i += 1;
    };

    check_corten_bindings(body.stream())?;
    let mut fields = TokenStream::new();
    let mut lets = TokenStream::new();
    // A lifetime for each parameter with an elided one.
    let mut elided: Vec<TokenStream> = Vec::new();
    // `impl Trait` parameters, each a type parameter named after its field, with its bounds.
    let mut impl_params: Vec<(Ident, TokenStream)> = Vec::new();
    // Each parameter's name and type as written, for a view's holes.
    let mut typed: Vec<(String, Vec<TokenTree>)> = Vec::new();
    // The parameters marked `#[local]`: a view's properties that live on the row's element, which
    // `fill` leaves alone. The attribute is the macro's, so the struct's field does not get it.
    let mut local: Vec<(String, Span)> = Vec::new();
    let list = split(params.stream(), ',');
    let impl_lifetime = impl_lifetime(&list)?;
    for param in list {
        let mut p = 0;
        let mut field_attrs = Vec::new();
        let mut marked = None;
        while is_punct(param.get(p), '#') {
            if is_prop(&param[p..p + 2]) {
                return err(
                    param[p].span(),
                    "#[prop] is gone: pass the value to the handler that uses it, on:connect={js::start(signal, value)}",
                );
            }
            if names_attr(&param[p..p + 2], "local") {
                if !is_word_attr(&param[p..p + 2], "local") {
                    return err(param[p].span(), "#[local] takes no arguments: write #[local] before the parameter");
                }
                if args.view.is_none() {
                    return err(
                        param[p].span(),
                        "#[local] marks a property of a view that lives on the row's element, which fill leaves alone: it goes on a parameter of a #[component(view)]",
                    );
                }
                if marked.is_some() {
                    return err(param[p].span(), "#[local] is written once on a parameter");
                }
                marked = Some(param[p].span());
                p += 2;
                continue;
            }
            field_attrs.extend(param[p..p + 2].iter().cloned());
            p += 2;
        }
        if is_ident(param.get(p), "mut") {
            p += 1;
        }
        let (Some(TokenTree::Ident(field)), true) = (param.get(p), is_punct(param.get(p + 1), ':')) else {
            let span = param.first().map_or(params.span(), TokenTree::span);
            return err(span, "component parameters are `name: Type`");
        };
        typed.push((field.to_string(), param[p + 2..].to_vec()));
        if let Some(span) = marked {
            local.push((field.to_string(), span));
        }
        let number = if is_ident(param.get(p + 2), "impl") { impl_lifetime } else { typed.len() };
        let (mut ty, named) = name_elided_lifetimes(&param[p + 2..], number);
        if number == typed.len() {
            elided.extend(named);
        }
        // `children: impl Render` is a type parameter of the struct, as `C: Render` would be.
        let written: Vec<TokenTree> = ty.clone().into_iter().collect();
        if is_ident(written.first(), "impl") {
            let param_name = Ident::new(&format!("__CortenParam{}", impl_params.len()), field.span());
            impl_params.push((param_name.clone(), stream(written[1..].iter().cloned())));
            ty = TokenTree::Ident(param_name).into();
        }
        fields.extend(stream(field_attrs));
        fields.extend(stream(vis.iter().cloned()));
        fields.extend(q("__A0: __A1,", &[TokenTree::Ident(field.clone()).into(), ty]));
        // Located at the parameter, where an error about its lifetime then points.
        lets.extend(q_at(
            field.span(),
            "#[allow(unused_variables)] let __A0 = (&::corten::view::__private::Param(&self.__A0)).__param();",
            &[TokenTree::Ident(field.clone()).into()],
        ));
    }

    if !elided.is_empty() {
        // `title: &str` needs a named lifetime in a struct field. As in a function's signature, two
        // parameters have two, so what is given to one says nothing about the other (an `impl` type
        // has another's: `impl_lifetime`).
        let mut named = vec![TokenTree::Punct(Punct::new('<', Spacing::Alone))];
        for (i, lifetime) in elided.into_iter().enumerate() {
            if i > 0 {
                named.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
            }
            named.extend(lifetime);
        }
        if generics.len() > 2 {
            named.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
            named.extend(generics[1..].iter().cloned());
        } else {
            named.push(TokenTree::Punct(Punct::new('>', Spacing::Alone)));
        }
        generics = named;
    }
    if !impl_params.is_empty() {
        let mut list: Vec<TokenTree> = if generics.len() > 2 {
            let mut list = generics[..generics.len() - 1].to_vec();
            list.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
            list
        } else {
            vec![TokenTree::Punct(Punct::new('<', Spacing::Alone))]
        };
        for (i, (param_name, bounds)) in impl_params.iter().enumerate() {
            if i > 0 {
                list.push(TokenTree::Punct(Punct::new(',', Spacing::Alone)));
            }
            list.push(TokenTree::Ident(param_name.clone()));
            list.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
            list.extend(bounds.clone());
        }
        list.push(TokenTree::Punct(Punct::new('>', Spacing::Alone)));
        generics = list;
    }
    let (impl_generics, type_generics) = split_generics(&generics);

    // Refs (`let (rows, rest) = refs();`) and the scope they belong to: the component's one root
    // element, marked `data-scope` by its html!.
    let scope_name = match crate::script::prefix() {
        Some(prefix) => format!("{prefix}-{}", crate::names::kebab(&name.to_string())),
        None => crate::names::kebab(&name.to_string()),
    };
    let css = args.css;
    let css_owner = match &css {
        Some(CssArg::Of { path, owner, .. }) => Some((path.clone(), owner.clone())),
        _ => None,
    };
    let (css, own_css) = match &css {
        None => (None, false),
        Some(CssArg::Own(span)) => (Some(Css::read(&name, *span)?), true),
        Some(CssArg::Of { owner, sheet, .. }) => {
            if owner.to_string() == name.to_string() {
                return err(owner.span(), "css = names another component; for this component's own stylesheet write css");
            }
            let Some(sheet) = sheet else { unreachable!("expand asks the owner's module for its sheet first") };
            (Some(Css::read_at(owner, std::path::PathBuf::from(sheet), owner.span())?), false)
        }
    };
    let view = match args.view {
        Some(span) => Some(crate::html::view_of(&body, &name.to_string(), &typed, &local, css.as_ref(), span)?),
        None => None,
    };
    // A view's number property is a JavaScript number in the page: debug builds stop a value it
    // cannot hold exactly (a u64 past 2^53), as for a handler's number argument.
    for field in view.iter().flat_map(|v| &v.numbers) {
        // `r#loop` is the field `r#loop` in Rust and the property `loop` in the page.
        let (ident, shown) = match field.strip_prefix("r#") {
            Some(plain) => (Ident::new_raw(plain, Span::call_site()), plain),
            None => (Ident::new(field, Span::call_site()), field.as_str()),
        };
        lets.extend(q(
            "::corten::script::__private::ViewNumber::check(&self.__A0, __A1);",
            &[TokenTree::Ident(ident).into(), literal(shown)],
        ));
    }
    let (script, js_owner) = match args.js {
        Some(JsArg::Own(span)) => {
            let file = format!("{}.js", crate::names::snake(&name.to_string()));
            let path = crate::style::locate(&file, span)?;
            (Some(crate::script::Module::read(&path, span)?), None)
        }
        Some(JsArg::Of { path, owner }) => {
            if owner.to_string() == name.to_string() || owner.to_string() == "Self" {
                return err(owner.span(), "js = names another component; for this component's own script write js");
            }
            (None, Some((path, owner)))
        }
        None => (None, None),
    };
    let (body, has_refs, exported_refs) = refs(&body, &scope_name, &name, &vis, script.is_some())?;
    let scoped = args.root || has_refs || script.as_ref().is_some_and(|s| s.keeps);
    if returns_classes && (script.is_some() || js_owner.is_some() || view.is_some() || scoped) {
        return err(
            name.span(),
            format!("{name} returns classes, which a caller puts on its own element, so it has no markup to give a script, refs, a scope or a view"),
        );
    }
    let body = if scoped { mark_root(&body, &scope_name)? } else { body };

    let mut used = Vec::new();
    let mut errors = Vec::new();
    let body = match &css {
        Some(css) => {
            let mut copy = Group::new(Delimiter::Brace, css.rewrite(body.stream(), false, &mut used, &mut errors));
            copy.set_span(body.span());
            copy
        }
        None => body,
    };
    // Beside the component, not in its place, so the compiler checks everything else in this build.
    // In a constant, not in the module: rustc leaves out the unknown names of a module that has a
    // `compile_error!` straight in it.
    let mut out: TokenStream =
        errors.iter().flat_map(|(span, message)| q("const _: () = { __A0 };", &[compile_error(*span, message)])).collect();
    out.extend(stream(attrs));
    out.extend(stream(vis.iter().cloned()));
    out.extend(q(
        "struct __A0 __A1 __A2",
        &[TokenTree::Ident(name.clone()).into(), stream(generics.clone()), stream(where_clause.clone())],
    ));
    out.extend([TokenTree::Group(Group::new(Delimiter::Brace, fields))]);
    // Give every component body its own capability, including nested items.
    // Unqualified corten paths still resolve to the same public API.
    let mut scope = if scoped {
        q("#[allow(unused_imports)] use ::corten;", &[])
    } else {
        q("#[allow(unused_imports)] use ::corten::__private::without_root as corten;", &[])
    };
    let mut items = exported_refs;
    // The names this component's constant takes for the whole program (`crate::id::guards`).
    let mut guarded: Vec<(&str, String, bool)> = Vec::new();
    // The constant the app lists: the component's script and its own stylesheet.
    if let Some(css) = &css {
        // A helper (`css = Owner`) uses the owner's constants, so its uses count for the owner.
        let (path, style_owner) = css_owner.clone().unwrap_or_else(|| (TokenStream::new(), name.clone()));
        if own_css {
            items.extend(css.items(&name));
            // Two components that style `.{prefix}__*` fail to build, not the app when it starts.
            // A library's classes are not prefixed, so its `Card` and the app's clash at any version.
            guarded.push(("two_components_style", css.prefix.clone(), false));
        }
        scope.extend(css.scope(&path, &style_owner, &used));
    }
    let has_constant = own_css || script.is_some() || view.is_some();
    // `corten/views` exports one class of a name, unprefixed, so two views of one name fail to
    // build, at any version.
    if view.is_some() {
        guarded.push(("two_views_are", name.to_string(), false));
    }
    if let Some(module) = &script {
        // Two components whose scripts are served at one URL fail to build.
        guarded.push(("two_scripts_are", module.name.clone(), true));
        // Beside the component, named after it, so two components in one file each have their
        // own, and a part of it (`js = Owner`) can use it; `js` inside `render`.
        let module_name = js_module(&name);
        items.extend(module.module(
            q("#[doc(hidden)] pub(crate)", &[]),
            module_name.clone(),
            q("::core::option::Option::None", &[]),
            // A scoped component's handlers are its own wherever they render, children a child
            // renders included, and a part's.
            scoped.then_some(scope_name.as_str()),
            None,
        ));
        scope.extend(q("#[allow(unused_imports)] use __A0 as js;", &[TokenTree::Ident(module_name).into()]));
    }
    if let Some((path, owner)) = &js_owner {
        // The owner's handlers, through its module: Rust's visibility of it decides which
        // components can use them, and an owner without a script is an error at its name.
        let mut module = path.clone();
        module.extend([TokenTree::Ident(js_module(owner))]);
        let mut owner_path = path.clone();
        owner_path.extend([TokenTree::Ident(owner.clone())]);
        scope.extend(q(
            "#[allow(unused_imports)] use __A0 as _; #[allow(unused_imports)] use __A1 as js;",
            &[owner_path, module.clone()],
        ));
    }
    // A part (`css = Owner`, `js = Owner`) renders as its owner, which the app lists.
    let owner = if has_constant {
        Some(TokenTree::Ident(name.clone()).into())
    } else {
        css_owner.or(js_owner.clone()).map(|(path, owner)| {
            let mut out = path;
            out.extend([TokenTree::Ident(owner)]);
            out
        })
    };
    if has_constant {
        let names: Vec<_> = guarded.iter().map(|(what, n, v)| (*what, n.as_str(), *v)).collect();
        items.extend(crate::id::guards(&name.to_string(), &names));
        let some = |t: Option<TokenStream>| match t {
            Some(t) => q("::core::option::Option::Some(__A0)", &[t]),
            None => q("::core::option::Option::None", &[]),
        };
        let style = if own_css { css.as_ref().map(Css::style) } else { None };
        let doc = format!(" The script, stylesheet and view of the `{name}` component, for `App::components`.");
        let view = view.as_ref().map(|v| {
            q(
                "::corten::script::ViewDef { class: __A0, js: __A1, ts: __A2 }",
                &[literal(&name.to_string()), literal(&v.js), literal(&v.ts)],
            )
        });
        items.extend(q(
            "#[doc = __A0] #[allow(non_upper_case_globals, dead_code)] __A5 const __A1: ::corten::Component = ::corten::Component {
                name: __A2,
                script: __A3,
                style: __A4,
                event: ::core::option::Option::None,
                view: __A6,
                anchor: __A7,
            };",
            &[
                literal(&doc),
                TokenTree::Ident(name.clone()).into(),
                literal(&name.to_string()),
                some(script.as_ref().map(|s| s.literal(""))),
                some(style),
                stream(vis.iter().cloned()),
                some(view),
                crate::id::anchor(&name.to_string()),
            ],
        ));
    }
    let used = match owner {
        Some(owner) => q("#[cfg(debug_assertions)] ::corten::style::__private::rendered(&__A0);", &[owner]),
        None => TokenStream::new(),
    };
    if returns_classes {
        if css.is_none() {
            return err(
                name.span(),
                format!(
                    "{name} returns classes, so it is a look: #[component(css)] (or css = Owner), its classes from a stylesheet"
                ),
            );
        }
        // The classes, with the stylesheet's constants in scope, written where `class={..}` is.
        let mut markup = scope;
        markup.extend(q(
            "::corten::style::ClassList::write_classes(&__A0, __corten_component_out);",
            &[TokenTree::Group(body).into()],
        ));
        let markup = TokenTree::Group(Group::new(Delimiter::Brace, markup));
        let write = q(
            "fn write_classes(&self, __corten_component_out: &mut ::std::string::String) {
                #[allow(unused_imports)]
                use ::corten::view::__private::{ParamCopy as _, ParamRef as _};
                __A0
                __A1
                __A2
            }",
            &[lets, markup.into(), used],
        );
        out.extend(q(
            "#[automatically_derived] impl __A0 ::corten::style::ClassList for __A1 __A2 __A3",
            &[
                impl_generics,
                TokenTree::Ident(Ident::new(&name.to_string(), name.span())).into(),
                type_generics,
                stream(where_clause),
            ],
        ));
        out.extend([TokenTree::Group(Group::new(Delimiter::Brace, write))]);
        out.extend(items);
        return Ok(out);
    }
    let doc_body = body.clone();
    // A document's part is drawn as the whole is: with its script's handlers (`js`) and its
    // stylesheet's classes in scope, under its root when it has one.
    let doc_scope = scope.clone();
    let doc_used = used.clone();
    let render_fn = if returns_patch { "::corten::view::__private::render_patch" } else { "::corten::view::Render::render" };
    let draw = if scoped {
        q(
            &format!(
                "let _: ::corten::view::__private::RootDrawn = ::corten::script::__private::scoped_into(
                    &::core::option::Option::Some(__A1), __corten_component_out,
                    |__corten_component_out| ::corten::view::__private::draw_marked(
                        &__A0, |root| {render_fn}(root, __corten_component_out)
                    )
                );"
            ),
            &[TokenTree::Group(body).into(), literal(&scope_name)],
        )
    } else {
        q(&format!("{render_fn}(&__A0, __corten_component_out);"), &[TokenTree::Group(body).into()])
    };
    // The stylesheet's classes are in scope only around the markup: a class named like the
    // component (`.card` in `Card`'s stylesheet) is what `{Card}` means there, while the
    // component's own `Component` constant stays reachable outside, for `rendered`.
    let mut markup = scope;
    markup.extend(draw);
    let markup = TokenTree::Group(Group::new(Delimiter::Brace, markup));
    if returns_patch {
        for path in ["::corten::view::__private::PatchSealed", "::corten::view::Patch"] {
            out.extend(q(
                &format!("#[automatically_derived] impl __A0 {path} for __A1 __A2 __A3 {{}}"),
                &[
                    impl_generics.clone(),
                    TokenTree::Ident(Ident::new(&name.to_string(), name.span())).into(),
                    type_generics.clone(),
                    stream(where_clause.clone()),
                ],
            ));
        }
    }
    if returns_doc {
        let draw = "::corten::view::Document::render_part(&__A0, __corten_component_out, __corten_part)";
        let draw = if scoped {
            q(
                "let _: ::corten::view::__private::RootDrawn = ::corten::script::__private::scoped_into(
                    &::core::option::Option::Some(__A1), __corten_component_out,
                    |__corten_component_out| ::corten::view::__private::draw_marked(
                        &__A0, |root| ::corten::view::Document::render_part(root, __corten_component_out, __corten_part)
                    )
                );",
                &[TokenTree::Group(doc_body).into(), literal(&scope_name)],
            )
        } else {
            q(&format!("{draw};"), &[TokenTree::Group(doc_body).into()])
        };
        let mut part = doc_scope;
        part.extend(draw);
        let render_part = q(
            "fn render_part(&self, __corten_component_out: &mut ::std::string::String, __corten_part: ::corten::view::Part) {
                #[allow(unused_imports)]
                use ::corten::view::__private::{ParamCopy as _, ParamRef as _};
                __A0
                __A1
                __A2
            }",
            &[lets.clone(), TokenTree::Group(Group::new(Delimiter::Brace, part)).into(), doc_used],
        );
        out.extend(q(
            "#[automatically_derived] impl __A0 ::corten::view::Document for __A1 __A2 __A3",
            &[
                impl_generics.clone(),
                TokenTree::Ident(Ident::new(&name.to_string(), name.span())).into(),
                type_generics.clone(),
                stream(where_clause.clone()),
            ],
        ));
        out.extend([TokenTree::Group(Group::new(Delimiter::Brace, render_part))]);
    }
    // Expanding a document's body again here would give the full render a different
    // layout key from a swap. A patch must still go through render_patch's check.
    let mut render = if returns_doc && !returns_patch {
        q(
            "fn render(&self, __corten_component_out: &mut ::std::string::String) {
                ::corten::view::Document::render_part(self, __corten_component_out, ::corten::view::Part::Full);
            }",
            &[],
        )
    } else {
        q(
            "fn render(&self, __corten_component_out: &mut ::std::string::String) {
                #[allow(unused_imports)]
                use ::corten::view::__private::{ParamCopy as _, ParamRef as _};
                __A0
                __A1
                __A2
            }",
            &[lets, markup.into(), used],
        )
    };
    // A component's own string (`to_html`, which a patch is rendered with) starts at the size this
    // component last rendered to, as an `html!` call site's does: one allocation, not a buffer
    // grown from empty. Never below 256 bytes, as `html!`'s.
    render.extend(q(
        "fn to_html(&self) -> ::std::string::String {
            static SIZE: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(0);
            let mut out = ::std::string::String::with_capacity(SIZE.load(::std::sync::atomic::Ordering::Relaxed).max(256));
            ::corten::view::Render::render(self, &mut out);
            SIZE.store(out.len() + out.len() / 8, ::std::sync::atomic::Ordering::Relaxed);
            out
        }",
        &[],
    ));
    out.extend(q(
        "#[automatically_derived] impl __A0 ::corten::view::Render for __A1 __A2 __A3",
        &[
            impl_generics,
            TokenTree::Ident(Ident::new(&name.to_string(), name.span())).into(),
            type_generics,
            stream(where_clause),
        ],
    ));
    out.extend([TokenTree::Group(Group::new(Delimiter::Brace, render))]);
    out.extend(items);
    Ok(out)
}

// The leading segment of corten::__CORTEN_LOCAL_ROOT is in the type
// namespace. A local variable or function named corten cannot redirect it.
fn check_corten_bindings(body: TokenStream) -> Result<(), Error> {
    let tokens: Vec<_> = body.into_iter().collect();
    let mut names = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let id = match token {
            TokenTree::Group(g) => {
                check_corten_bindings(g.stream())?;
                continue;
            }
            TokenTree::Ident(id) => id,
            _ => continue,
        };
        let rest = &tokens[i + 1..];
        let tree = match id.to_string().as_str() {
            "use" => rest,
            "extern" if is_ident(rest.first(), "crate") => &rest[1..],
            "mod" | "struct" | "enum" | "union" | "type" | "trait" => {
                if let Some(TokenTree::Ident(name)) = rest.first() {
                    names.push(name.clone());
                }
                continue;
            }
            _ => continue,
        };
        // Not an SVG <use> or an impl Trait's use<...> capture list.
        let end = tree.iter().position(|t| match t {
            TokenTree::Ident(_) => false,
            TokenTree::Group(g) => g.delimiter() != Delimiter::Brace,
            TokenTree::Punct(p) => !matches!(p.as_char(), ':' | '*'),
            TokenTree::Literal(_) => true,
        });
        if let Some(end) = end.filter(|&end| is_punct(tree.get(end), ';')) {
            crate::tokens::use_tree(&tree[..end], None, &mut names);
        }
    }
    if let Some(name) = names.iter().find(|name| matches!(name.to_string().as_str(), "corten" | "r#corten")) {
        return err(name.span(), "a component body cannot rebind `corten`; use `::corten::...` or rename the import or type");
    }
    Ok(())
}

/// True for the parameter attribute `#[prop]` (no longer supported).
fn is_prop(attr: &[TokenTree]) -> bool {
    is_word_attr(attr, "prop")
}

/// True for the parameter attribute `#[word]`, alone.
fn is_word_attr(attr: &[TokenTree], word: &str) -> bool {
    names_attr(attr, word) && matches!(attr, [_, TokenTree::Group(g)] if g.stream().into_iter().count() == 1)
}

/// True for a parameter attribute whose path is `word`, with or without arguments (`#[word]`,
/// `#[word(..)]`, `#[word = ..]`).
fn names_attr(attr: &[TokenTree], word: &str) -> bool {
    matches!(attr, [TokenTree::Punct(p), TokenTree::Group(g)] if p.as_char() == '#' && g.delimiter() == Delimiter::Bracket && {
        let mut inner = g.stream().into_iter();
        is_ident(inner.next().as_ref(), word) && !matches!(inner.next(), Some(TokenTree::Punct(p)) if p.as_char() == ':')
    })
}

/// Replaces `let (rows, rest) = refs();` with local refs, and `let row: Ref<..> = refs();`
/// with a ref from the component's generated, named bundle. Both forms give the owner a root.
fn refs(
    body: &Group,
    scope: &str,
    component: &Ident,
    vis: &[TokenTree],
    own_script: bool,
) -> Result<(Group, bool, TokenStream), Error> {
    let tokens: Vec<TokenTree> = body.stream().into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::with_capacity(tokens.len());
    let mut found = false;
    let mut getters = TokenStream::new();
    let bundle = || TokenTree::Ident(Ident::new(&format!("{component}Refs"), component.span())).into();
    let visibility = stream(vis.iter().cloned());
    let mut seen = std::collections::BTreeMap::new();
    let mut record = |n: &Ident, exported| {
        let name = ref_name(n)?;
        if seen.insert(name.clone(), exported).is_some_and(|was_exported| was_exported || exported) {
            return err(n.span(), format!("duplicate ref `{name}`: an exported ref's name must be unique in its component"));
        }
        Ok(name)
    };
    let mut i = 0;
    while i < tokens.len() {
        let is_refs_call = |at: usize| {
            is_ident(tokens.get(at), "refs")
                && matches!(tokens.get(at + 1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty())
        };
        if is_ident(tokens.get(i), "let") && is_punct(tokens.get(i + 2), ':') {
            // The type can contain groups and generic arguments. The exact RHS is three
            // top-level tokens before the statement's semicolon: `= refs ()`.
            let end = tokens[i + 3..].iter().position(|t| is_punct(Some(t), ';')).map(|offset| i + 3 + offset);
            if let Some(eq) = end
                .and_then(|end| end.checked_sub(3))
                .filter(|&eq| eq > i + 3 && is_punct(tokens.get(eq), '=') && is_refs_call(eq + 1))
            {
                let Some(TokenTree::Ident(n)) = tokens.get(i + 1) else {
                    return err(tokens[i + 1].span(), "an exported ref names one variable: let row: Ref<El> = refs();");
                };
                if !own_script {
                    return err(n.span(), "only the owner of a script (#[component(js)]) can export a ref");
                }
                if let Some(span) = conditional_ref_attr(&tokens[..i]) {
                    return err(span, "an exported ref cannot be conditional; put the condition on the component instead");
                }
                let name = record(n, true)?;
                let ident = TokenTree::Ident(n.clone());
                getters.extend(q(
                    "#[doc = __A3] #[inline] __A0 const fn __A1(self) -> <__A2 as ::corten::script::__private::ExportRef>::Exported {
                        ::corten::script::__private::new_exported_ref(__A4, __A5)
                    }",
                    &[
                        visibility.clone(),
                        ident.clone().into(),
                        stream(tokens[i + 3..eq].iter().cloned()),
                        literal(&format!(" The `{name}` ref of `{component}`.")),
                        literal(scope),
                        literal(&name),
                    ],
                ));
                out.extend(q("let __A0 = ::corten::script::__private::own_ref(__A1.__A0())", &[ident.into(), bundle()]));
                found = true;
                i = eq + 3;
                continue;
            }
        }
        if is_ident(tokens.get(i), "let") && is_punct(tokens.get(i + 2), '=') && is_refs_call(i + 3) {
            let names: Vec<Ident> = match &tokens[i + 1] {
                TokenTree::Ident(one) => vec![one.clone()],
                TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
                    let mut list = Vec::new();
                    for part in split(g.stream(), ',') {
                        match part.as_slice() {
                            [TokenTree::Ident(n)] => list.push(n.clone()),
                            [first, ..] => return err(first.span(), "refs() names plain variables: let (rows, rest) = refs();"),
                            [] => {}
                        }
                    }
                    list
                }
                other => return err(other.span(), "refs() names plain variables: let (rows, rest) = refs();"),
            };
            let mut make = |n: &Ident| {
                let name = record(n, false)?;
                Ok::<_, Error>(q(
                    "::corten::script::__private::new_ref::<_, _, _, _>(__A0, __A1)",
                    &[literal(scope), literal(&name)],
                ))
            };
            let value = if names.len() == 1 && matches!(tokens[i + 1], TokenTree::Ident(_)) {
                make(&names[0])?
            } else {
                let mut list = TokenStream::new();
                for n in &names {
                    list.extend(make(n)?);
                    list.extend(q(",", &[]));
                }
                crate::tokens::parens(list)
            };
            out.extend(tokens[i..i + 3].iter().cloned());
            out.extend(value);
            found = true;
            i += 5;
            continue;
        }
        if is_refs_call(i) {
            return err(tokens[i].span(), "refs() goes at the top of a component's body: let (rows, rest) = refs();");
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    let items = if getters.is_empty() {
        TokenStream::new()
    } else {
        let doc = format!(" The exported refs of `{component}`, for parts rendered inside it.");
        q(
            "#[doc = __A0] #[derive(Clone, Copy)] __A1 struct __A2;
             impl __A2 { __A3 }",
            &[literal(&doc), visibility, bundle(), getters],
        )
    };
    let mut copy = Group::new(Delimiter::Brace, stream(out));
    copy.set_span(body.span());
    Ok((copy, found, items))
}

fn conditional_ref_attr(mut before: &[TokenTree]) -> Option<Span> {
    while let [rest @ .., TokenTree::Punct(hash), TokenTree::Group(attr)] = before {
        if hash.as_char() != '#' || attr.delimiter() != Delimiter::Bracket {
            break;
        }
        // A raw identifier (`r#cfg`) names the same attribute.
        let name = attr.stream().into_iter().next().map(|t| t.to_string());
        if matches!(name.as_deref().map(|n| n.strip_prefix("r#").unwrap_or(n)), Some("cfg" | "cfg_attr")) {
            return Some(hash.span());
        }
        before = rest;
    }
    None
}

fn ref_name(n: &Ident) -> Result<String, Error> {
    let name = n.to_string();
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return err(n.span(), format!("{name}: a ref is a snake_case variable, its name in the page"));
    }
    Ok(name)
}

/// Tells the body's final `html! { .. }` to mark its root element with the component's scope.
fn mark_root(body: &Group, scope: &str) -> Result<Group, Error> {
    let mut tokens: Vec<TokenTree> = body.stream().into_iter().collect();
    let n = tokens.len();
    let at_end = n >= 3
        && matches!(tokens.get(n - 3), Some(TokenTree::Ident(_)))
        && is_punct(tokens.get(n - 2), '!')
        && matches!(tokens.get(n - 1), Some(TokenTree::Group(_)));
    if !at_end {
        return err(
            body.span(),
            "a component with root, refs, or a script that keeps state (keep) ends with html! { <root> .. </root> }: the root element is where its refs and state end",
        );
    }
    let TokenTree::Group(g) = &tokens[n - 1] else { unreachable!() };
    let mut inner = q("@ scope __A0 ;", &[literal(scope)]);
    inner.extend(g.stream());
    let mut marked = Group::new(g.delimiter(), inner);
    marked.set_span(g.span());
    tokens[n - 1] = TokenTree::Group(marked);
    let mut copy = Group::new(Delimiter::Brace, stream(tokens));
    copy.set_span(body.span());
    Ok(copy)
}

/// The number of the parameter whose lifetime is meant by one left out in an `impl` type: the first
/// parameter of another type that leaves one out, or else the first `impl` type that does, for all
/// of them. The field of an `impl` parameter is only a type parameter, and a lifetime in its bounds
/// alone (`impl Render + '_`) is one the struct never uses, which Rust refuses.
fn impl_lifetime(params: &[Vec<TokenTree>]) -> Result<usize, Error> {
    let (mut first, mut outlives, mut elsewhere) = (0, None, false);
    for (i, param) in params.iter().enumerate() {
        let Some(colon) = param.iter().position(|t| is_punct(Some(t), ':')) else { continue };
        let ty = &param[colon + 1..];
        if name_elided_lifetimes(ty, i + 1).1.is_none() {
            continue;
        }
        if !is_ident(ty.first(), "impl") {
            return Ok(i + 1);
        }
        if first == 0 {
            first = i + 1;
        }
        for bound in split(stream(ty[1..].iter().cloned()), '+') {
            if bound.len() == 2 && is_punct(bound.first(), '\'') && is_ident(bound.get(1), "_") {
                outlives.get_or_insert(bound[1].span());
            } else {
                elsewhere |= name_elided_lifetimes(&bound, i + 1).1.is_some();
            }
        }
    }
    match outlives {
        Some(span) if !elsewhere => {
            err(span, "leave out + '_: no other parameter leaves one out, and an impl type may borrow without it")
        }
        _ => Ok(first),
    }
}

/// The lifetime of a component's parameter number `param`, `'__corten2`, located at `at`.
fn lifetime(param: usize, at: Span) -> TokenStream {
    q_at(at, &format!("'__corten{param}"), &[])
}

/// In a parameter's type, `&T` becomes `&'__corten2 T` and `'_` becomes `'__corten2`, the lifetime
/// of parameter number `param`, except in the arguments of `Fn(..)` sugar and in a `fn(..)` pointer,
/// where elision means something else. Gives the lifetime too when it named one, located at the
/// first.
fn name_elided_lifetimes(tokens: &[TokenTree], param: usize) -> (TokenStream, Option<TokenStream>) {
    let mut out: Vec<TokenTree> = Vec::new();
    let mut named = None;
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Punct(p) if p.as_char() == '&' => {
                out.push(tokens[i].clone());
                if !is_punct(tokens.get(i + 1), '\'') {
                    let lifetime = lifetime(param, p.span());
                    out.extend(lifetime.clone());
                    named.get_or_insert(lifetime);
                }
            }
            TokenTree::Punct(p) if p.as_char() == '\'' && is_ident(tokens.get(i + 1), "_") => {
                let lifetime = lifetime(param, tokens[i + 1].span());
                out.extend(lifetime.clone());
                named.get_or_insert(lifetime);
                i += 1;
            }
            TokenTree::Ident(id) if id.to_string() == "fn" => {
                // A borrowed argument that shows (`&` or `'_`) leaves the whole pointer to Rust:
                // `fn(&Row) -> &str` takes any row and gives what it borrows from it. With none
                // (`fn() -> &str`, or `fn(Line) -> &str`, where the name `Line` hides a lifetime and
                // Rust alone would refuse the pointer) the result borrows what the parameter does.
                if name_elided_lifetimes(&tokens[i + 1..i + 2], param).1.is_some() {
                    let end = pointer_end(tokens, i + 2);
                    out.extend(tokens[i..end].iter().cloned());
                    i = end;
                    continue;
                }
                out.push(tokens[i].clone());
            }
            TokenTree::Group(g) => {
                let after_fn = matches!(out.last(), Some(TokenTree::Ident(id)) if matches!(id.to_string().as_str(), "Fn" | "FnMut" | "FnOnce"));
                let mut inner = g.stream();
                if !after_fn {
                    let (types, first) = name_elided_lifetimes(&inner.into_iter().collect::<Vec<_>>(), param);
                    inner = types;
                    named = named.or(first);
                }
                let mut copy = Group::new(g.delimiter(), inner);
                copy.set_span(g.span());
                out.push(TokenTree::Group(copy));
            }
            other => out.push(other.clone()),
        }
        i += 1;
    }
    (stream(out), named)
}

/// Where a `fn(..)` pointer whose arguments end before `at` ends: there, or after its `-> T`.
fn pointer_end(tokens: &[TokenTree], at: usize) -> usize {
    if !(is_punct(tokens.get(at), '-') && is_punct(tokens.get(at + 1), '>')) {
        return at;
    }
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(at + 2) {
        match token {
            TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
            TokenTree::Punct(p) if p.as_char() == '>' && !is_punct(tokens.get(i - 1), '-') => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
            }
            TokenTree::Punct(p) if p.as_char() == ',' && depth == 0 => return i,
            _ => {}
        }
    }
    tokens.len()
}

/// Splits tokens at top-level `sep`; `<..>` nests (`->` does not close it).
pub(crate) fn split(tokens: TokenStream, sep: char) -> Vec<Vec<TokenTree>> {
    let mut parts = vec![Vec::new()];
    let mut depth = 0i32;
    let mut previous_dash = false;
    for token in tokens {
        if let TokenTree::Punct(p) = &token {
            match p.as_char() {
                '<' => depth += 1,
                '>' if !previous_dash => depth -= 1,
                c if c == sep && depth == 0 => {
                    parts.push(Vec::new());
                    previous_dash = false;
                    continue;
                }
                _ => {}
            }
            previous_dash = p.as_char() == '-' && p.spacing() == Spacing::Joint;
        } else {
            previous_dash = false;
        }
        parts.last_mut().expect("never empty").push(token);
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// An enum body's variants, split at its top-level commas. Unlike [`split`], a `<` nests only
/// where it opens generic arguments or a qualified path (`size_of::<Pair<u8, u16>>()`,
/// `<HashMap<u8, u16> as Trait>::N`): one after a value is an operator (`B = 1 << 1`, both of
/// its `<`), which would otherwise hide every comma after it. A `>` after `-` is an arrow's
/// (`fn() -> u8`), not a close.
pub(crate) fn variants(tokens: TokenStream) -> Vec<Vec<TokenTree>> {
    let mut parts = vec![Vec::new()];
    let mut depth = 0i32;
    // The token before: a value (an operand), the `-` of an arrow, or the first `<` of a shift.
    let (mut value, mut dash, mut shift) = (false, false, false);
    for token in tokens {
        if let TokenTree::Punct(p) = &token {
            match p.as_char() {
                '<' if shift => {}
                '<' if depth > 0 || !value => depth += 1,
                '>' if depth > 0 && !dash => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(Vec::new());
                    (value, dash, shift) = (false, false, false);
                    continue;
                }
                _ => {}
            }
            shift = p.as_char() == '<' && !shift && depth == 0 && value && p.spacing() == Spacing::Joint;
            dash = p.as_char() == '-' && p.spacing() == Spacing::Joint;
            value = false;
        } else {
            (value, dash, shift) = (true, false, false);
        }
        parts.last_mut().expect("never empty").push(token);
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// `<'a, T: Render = Foo, const N: usize>` gives the impl list without defaults
/// (`<'a, T: Render, const N: usize>`) and the type's arguments (`<'a, T, N>`).
pub(crate) fn split_generics(generics: &[TokenTree]) -> (TokenStream, TokenStream) {
    if generics.len() < 2 {
        return (TokenStream::new(), TokenStream::new());
    }
    let inner: TokenStream = generics[1..generics.len() - 1].iter().cloned().collect();
    let mut impl_params = Vec::new();
    let mut type_params = Vec::new();
    for param in split(inner, ',') {
        // A default is the `=` outside any angle brackets: `T: Iterator<Item = u8>` has none.
        // The `>` of an arrow (`Fn() -> u8`) closes nothing.
        let (mut depth, mut arrow) = (0i32, false);
        let default = param.iter().position(|t| {
            match t {
                TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
                TokenTree::Punct(p) if p.as_char() == '>' && !arrow => depth -= 1,
                _ => {}
            }
            arrow = matches!(t, TokenTree::Punct(p) if p.as_char() == '-' && p.spacing() == Spacing::Joint);
            depth == 0 && is_punct(Some(t), '=')
        });
        let without_default: Vec<TokenTree> = param[..default.unwrap_or(param.len())].to_vec();
        let name: Vec<TokenTree> = match param.first() {
            Some(TokenTree::Punct(p)) if p.as_char() == '\'' => param[..2].to_vec(),
            Some(TokenTree::Ident(id)) if id.to_string() == "const" => param[1..2].to_vec(),
            _ => param[..1].to_vec(),
        };
        impl_params.push(stream(without_default));
        type_params.push(stream(name));
    }
    let join = |parts: Vec<TokenStream>| {
        let mut out = q("<", &[]);
        for (i, part) in parts.into_iter().enumerate() {
            if i > 0 {
                out.extend(q(",", &[]));
            }
            out.extend(part);
        }
        out.extend(q(">", &[]));
        out
    };
    (join(impl_params), join(type_params))
}
