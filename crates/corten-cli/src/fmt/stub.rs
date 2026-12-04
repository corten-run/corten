//! One-shot scaffolding for direct calls. Rust markup is parsed by the formatter;
//! node --check parses the candidate JS module without importing or executing it.
use super::{Attr, Child, Kind, Node, Parser, Token, lex, matching};
use crate::handler_types::{element, event as event_type, snake};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{ErrorKind, Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(crate) const USAGE: &str = "corten stub <source.rs> <Component>::<handler> [--write]";
type Result<T> = std::result::Result<T, String>;

fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn tokens(s: &str) -> Result<Vec<Token>> {
    let mut ends = Vec::new();
    let ts: Vec<_> = lex(s)?.into_iter().filter(|t| !matches!(t.kind, Kind::LineComment | Kind::BlockComment)).collect();
    for t in &ts {
        match &s[t.start..t.end] {
            "(" => ends.push(")"),
            "[" => ends.push("]"),
            "{" => ends.push("}"),
            close @ (")" | "]" | "}") if ends.pop() != Some(close) => return Err("mismatched Rust delimiters".into()),
            _ => {}
        }
    }
    if !ends.is_empty() {
        return Err("unclosed Rust group".into());
    }
    Ok(ts)
}

fn words<'a>(s: &'a str, ts: &[Token]) -> Vec<&'a str> {
    ts.iter().map(|t| &s[t.start..t.end]).collect()
}

fn mentions_handler(path: &[&str], handler: &str) -> bool {
    matches!(path, [module, ":", ":", name] if module.strip_prefix("r#").unwrap_or(module) == "js" && name.strip_prefix("r#").unwrap_or(name) == handler)
}

/// Only direct, top-level component definitions. Skip whole groups so examples in
/// strings, attributes, macro definitions or another function never become owners.
fn body<'a>(source: &'a str, name: &str) -> Result<&'a str> {
    let ts = tokens(source)?;
    let w = words(source, &ts);
    let past = |i| matching(&ts, i).map(|n| n + 1).ok_or("unclosed Rust group");
    let mut found = None;
    let mut owned = false;
    let mut i = 0;
    while i < ts.len() {
        if w[i..].starts_with(&["#", "["]) {
            let end = past(i + 1)?;
            let attr = &w[i + 2..end - 1];
            let attr = attr.strip_prefix(&["corten", ":", ":"][..]).unwrap_or(attr);
            if let Some(args) = attr.strip_prefix(&["component", "("][..]).and_then(|a| a.strip_suffix(&[")"][..])) {
                owned = args.split(|a| *a == ",").any(|a| a == ["js"]);
            }
            i = end;
        } else if w[i] == "pub" {
            i += 1;
            if w.get(i) == Some(&"(") {
                i = past(i)?;
            }
        } else if owned && w[i..].starts_with(&["fn", name]) {
            i += 2;
            while i < ts.len() && !matches!(w[i], "{" | ";") {
                i = if ts[i].kind == Kind::Open { past(i)? } else { i + 1 };
            }
            if w.get(i) != Some(&"{") {
                return Err("expected a component body".into());
            }
            let end = past(i)?;
            if found.replace(&source[ts[i].end..ts[end - 1].start]).is_some() {
                return Err(format!("more than one definition of {name}"));
            }
            i = end;
            owned = false;
        } else {
            owned = false;
            i = if ts[i].kind == Kind::Open { past(i)? } else { i + 1 };
        }
    }
    found.ok_or_else(|| format!("no top-level #[component(js)] owner named {name} in this file"))
}

#[derive(Default)]
struct Markup {
    refs: BTreeMap<String, Vec<&'static str>>,
    calls: Vec<(String, String, Vec<String>)>,
}

impl Markup {
    fn visit(&mut self, nodes: &[Child], handler: &str, locals: &BTreeSet<&str>) -> Result<()> {
        let check_opaque = |words: &[&str]| {
            if let Some(name) = words.iter().find(|w| locals.contains(w.strip_prefix("r#").unwrap_or(w))) {
                return Err(format!("cannot determine binding count for {name} used in a Rust expression or forwarded prop"));
            }
            Ok(())
        };
        for child in nodes {
            match &child.node {
                Node::Element { name, attrs, children, component, .. } => {
                    for attr in attrs {
                        let Attr::Item(a) = attr else { continue };
                        let ts = tokens(&a.text)?;
                        let w = words(&a.text, &ts);
                        if w.first() == Some(&"ref") {
                            let ["ref", "=", "{", r, "}"] = w.as_slice() else {
                                return Err("expected a plain element ref binding".into());
                            };
                            if *component || !ident(r) {
                                return Err("expected a plain element ref binding".into());
                            }
                            self.refs.entry((*r).into()).or_default().push(element(name));
                            continue;
                        }
                        if !w.windows(4).any(|p| mentions_handler(p, handler)) {
                            // Passing the ref to a second plain handler does not bind it again.
                            let plain_call = matches!(w.as_slice(), ["on", ":", _, "=", "{", "js", ":", ":", _, "(", args @ .., ")", "}"] if !*component && args.iter().all(|t| *t == "," || ident(t)));
                            if !plain_call && let Some(start) = w.iter().position(|t| *t == "{") {
                                check_opaque(&w[start..])?;
                            }
                            continue;
                        }
                        let ["on", ":", event, "=", "{", "js", ":", ":", _, "(", args @ .., ")", "}"] = w.as_slice() else {
                            return Err(format!("{handler}: expected a direct on:event={{js::{handler}(...)}} call"));
                        };
                        if *component || !event.bytes().all(|b| b.is_ascii_lowercase()) {
                            return Err(format!(
                                "{handler}: component props, typed events and event modifiers need a manual signature"
                            ));
                        }
                        let mut params = Vec::new();
                        let args = args.strip_suffix(&[","][..]).unwrap_or(args);
                        if !args.is_empty() {
                            for arg in args.split(|t| *t == ",") {
                                let [arg] = arg else {
                                    return Err(format!("{handler}: cannot infer expression {}", arg.join("")));
                                };
                                if !ident(arg) || params.iter().any(|p| p == arg) {
                                    return Err(format!("{handler}: expected distinct, plainly named arguments, got {arg}"));
                                }
                                params.push((*arg).to_owned());
                            }
                        }
                        self.calls.push((name.clone(), (*event).into(), params));
                    }
                    if let Some(children) = children {
                        self.visit(children, handler, locals)?;
                    }
                }
                Node::Fragment { children, .. } => self.visit(children, handler, locals)?,
                Node::Block { .. } | Node::Match { .. } | Node::Leaf { inline: false, .. } => {
                    return Err("stub handles unconditional markup only; write this signature by hand".into());
                }
                Node::Leaf { text, inline: true } => check_opaque(&words(&text.text, &tokens(&text.text)?))?,
                Node::Comment(_) => {}
            }
        }
        Ok(())
    }
}

fn stub(source: &str, owner: &str, handler: &str) -> Result<String> {
    let src = body(source, owner)?;
    let ts = tokens(src)?;
    let w = words(src, &ts);
    let mut locals = BTreeSet::new();
    let mut i = 0;
    while w.get(i) == Some(&"let") {
        let end = w[i..].iter().position(|t| *t == ";").map(|n| i + n).ok_or("expected ;")?;
        let lhs = w[i + 1..end]
            .strip_suffix(&["=", "refs", "(", ")"][..])
            .ok_or("only let bindings from refs() are supported before html!")?;
        let lhs = match lhs {
            ["(", names @ .., ")"] => names.strip_suffix(&[","][..]).unwrap_or(names),
            [one] => std::slice::from_ref(one),
            _ => return Err("expected a plain refs() binding".into()),
        };
        for name in lhs.split(|t| *t == ",") {
            let [name] = name else {
                return Err("expected named refs".into());
            };
            if !ident(name) || !locals.insert(*name) {
                return Err("ambiguous ref declaration".into());
            }
        }
        i = end + 1;
    }
    if !w[i..].starts_with(&["html", "!", "{"]) || matching(&ts, i + 2) != Some(w.len() - 1) {
        return Err("expected a single final html! block after optional refs() declarations".into());
    }
    let nodes = Parser { src, tokens: &ts, i: i + 3, end: w.len() - 1 }.nodes(false)?;
    let mut markup = Markup::default();
    markup.visit(&nodes, handler, &locals)?;
    let used = w.windows(4).filter(|p| mentions_handler(p, handler)).count();
    if used == 0 {
        return Err(format!("no js::{handler} call in {owner}"));
    }
    if used != markup.calls.len() {
        return Err(format!("not every js::{handler} use is a supported element call"));
    }
    let mut signature = None;
    for (tag, event, args) in markup.calls {
        let mut params = Vec::new();
        for name in args {
            let ty = match name.as_str() {
                "event" => event_type(&event),
                "target" => element(&tag),
                "signal" => "AbortSignal",
                "scope" => return Err("the scope keyword needs a manual signature".into()),
                r if locals.contains(r) && markup.refs.get(r).is_some_and(|sites| sites.len() == 1) => markup.refs[r][0],
                _ => {
                    return Err(format!(
                        "{handler}: cannot infer {name}; expected event, target, signal or a single plain local ref"
                    ));
                }
            };
            params.push((name, ty));
        }
        if signature.as_ref().is_some_and(|first| first != &params) {
            return Err(format!("conflicting call sites for {handler}; write a shared signature by hand"));
        }
        signature = Some(params);
    }
    let params = signature.expect("at least one supported call");
    let mut js = String::new();
    if !params.is_empty() {
        js.push_str("/**\n");
        for (name, ty) in &params {
            js.push_str(&format!(" * @param {{{ty}}} {name}\n"));
        }
        js.push_str(" */\n");
    }
    let names = params.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    Ok(format!("{js}export function {handler}({names}) {{\n  // TODO: implement {handler}.\n}}\n"))
}

fn check_js(module: &str) -> Result<()> {
    let mut node = Command::new("node")
        .args(["--input-type=module", "--check", "-"])
        .env_remove("NODE_OPTIONS")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("need Node to syntax-check the module: {e}"))?;
    let sent = node.stdin.take().expect("piped stdin").write_all(module.as_bytes());
    let out = node.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "module rejected; nothing written: {}",
            err.lines().find(|l| l.starts_with("SyntaxError:")).unwrap_or("Node syntax check failed")
        ));
    }
    sent.map_err(|e| e.to_string())
}

/// An explicit export can silently shadow a name from `export *`: syntax checking alone
/// cannot detect that. Don't load the other module to find out. Be conservative even
/// about such a spelling in a comment or string. Comments are valid between the tokens.
fn may_reexport_all(module: &str) -> bool {
    module.match_indices("export").any(|(i, word)| {
        let mut rest = &module[i + word.len()..];
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if let Some(comment) = rest.strip_prefix("/*").and_then(|s| s.split_once("*/")) {
                rest = comment.1;
            } else if let Some(comment) = rest.strip_prefix("//") {
                rest = &comment[comment.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(comment.len())..];
            } else {
                return rest.starts_with('*');
            }
        }
    })
}

fn generate(path: &Path, selector: &str, write: bool) -> Result<(std::path::PathBuf, String)> {
    let (owner, handler) = selector.split_once("::").ok_or(USAGE)?;
    if !ident(owner)
        || !owner.starts_with(|c: char| c.is_ascii_uppercase())
        || !ident(handler)
        || path.extension().is_none_or(|x| x != "rs")
    {
        return Err(USAGE.into());
    }
    let snippet = stub(&fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?, owner, handler)?;
    let dest = path.with_file_name(format!("{}.js", snake(owner)));
    let io = |e: std::io::Error| format!("{}: {e}", dest.display());
    let existing = match fs::symlink_metadata(&dest) {
        Ok(m) if !m.is_file() => return Err(format!("{} is not a regular file", dest.display())),
        Ok(_) => Some(fs::read_to_string(&dest).map_err(io)?),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(io(e)),
    };
    let old = existing.as_deref().unwrap_or("");
    if !old.is_empty() {
        check_js(old)?;
        if may_reexport_all(old) {
            return Err("script may contain a wildcard re-export; write the handler by hand to avoid shadowing it".into());
        }
    }
    let mut addition = if old.is_empty() {
        format!("// @ts-check\n{snippet}")
    } else {
        format!("{}{snippet}", if old.ends_with('\n') { "\n" } else { "\n\n" })
    };
    if old.contains("\r\n") {
        addition = addition.replace('\n', "\r\n");
    }
    check_js(&format!("{old}{addition}"))?;
    if write {
        let mut options = OpenOptions::new();
        options.append(true).read(true);
        if existing.is_none() {
            options.create_new(true);
        }
        let mut file = options.open(&dest).map_err(io)?;
        file.try_lock().map_err(|e| format!("cannot lock {}: {e}", dest.display()))?;
        let mut now = String::new();
        file.rewind().map_err(io)?;
        file.read_to_string(&mut now).map_err(io)?;
        if now != old {
            return Err("script changed during preview; rerun the command".into());
        }
        file.write_all(addition.as_bytes()).map_err(io)?;
    }
    Ok((dest, addition))
}

pub(crate) fn run(args: &[String]) -> Result<()> {
    let (args, write) = if args.last().is_some_and(|a| a == "--write") { (&args[..args.len() - 1], true) } else { (args, false) };
    let [path, selector] = args else {
        return Err(USAGE.into());
    };
    let (dest, addition) = generate(Path::new(path), selector, write)?;
    if write {
        println!("Wrote {selector} to {}", dest.display());
    } else {
        eprintln!("Preview for {} (nothing written; append with --write):", dest.display());
        print!("{addition}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = include_str!("../../tests/fixtures/focus_card.rs");
    const STARTER: &str = include_str!("../../template/src/views.rs");

    #[test]
    fn real_components_use_dom_types_in_argument_order() {
        let js = stub(SAMPLE, "FocusCard", "moveFocus").unwrap();
        assert_eq!(
            js,
            "/**\n * @param {KeyboardEvent} event\n * @param {HTMLButtonElement} target\n * @param {AbortSignal} signal\n * @param {HTMLOutputElement} total\n */\nexport function moveFocus(event, target, signal, total) {\n  // TODO: implement moveFocus.\n}\n"
        );
        assert!(stub(STARTER, "ClickCounter", "count").unwrap().contains("@param {HTMLOutputElement} total"));
    }

    fn component(markup: &str) -> String {
        format!("#[component(js)] fn Panel() -> impl Render {{ html! {{ {markup} }} }}")
    }

    #[test]
    fn call_sites_must_agree() {
        let call = "<button on:click={js::go(target)}></button>";
        assert!(stub(&component(&call.repeat(2)), "Panel", "go").is_ok());
        for raw in ["js::r#go(target)", "r#js::go(target)"] {
            assert!(stub(&component(&format!("{call}<a on:click={{{raw}}}></a>")), "Panel", "go").is_err());
        }
        assert!(
            stub(&component(&format!("{call}<a on:click={{js::go(target)}}></a>")), "Panel", "go")
                .unwrap_err()
                .contains("conflicting")
        );
        assert!(
            stub(&component("<button on:click={js::go()}></button>"), "Panel", "go").unwrap().starts_with("export function go()")
        );
    }

    #[test]
    fn never_guess_unknown_args_or_cross_component_calls() {
        for (src, owner) in [
            (SAMPLE.replace("signal, total", "signal, self.value"), "FocusCard"),
            (SAMPLE.replace("signal, total", "signal, other"), "FocusCard"),
            (SAMPLE.replace("<div>", "<div ref={total}>"), "FocusCard"),
            (SAMPLE.replace("<div>", "<div ref={other.ref_name()}>"), "FocusCard"),
            (SAMPLE.replace("</div>", "{html! { <output ref={total}/> }}</div>"), "FocusCard"),
            (SAMPLE.replace("</div>", "<Forward part={total}/></div>"), "FocusCard"),
            (SAMPLE.replace("component(js)", "component(js = Elsewhere)"), "FocusCard"),
            (SAMPLE.replace("on:keydown", "on:document:keydown"), "FocusCard"),
            (SAMPLE.replace("on:keydown", "on:Saved"), "FocusCard"),
            (SAMPLE.replace("<div>", "<div> if true { <br> }"), "FocusCard"),
            (SAMPLE.replace("refs()", "refs(]"), "FocusCard"),
            (SAMPLE.to_owned(), "Other"),
        ] {
            assert!(stub(&src, owner, "moveFocus").is_err(), "{src}");
        }
        let decoy =
            format!("/* café */ macro_rules! example {{ () => {{ {SAMPLE} }} }} const S: &str = r#\"{SAMPLE}\"#; {SAMPLE}");
        assert!(stub(&decoy, "FocusCard", "moveFocus").is_ok());
    }

    #[test]
    #[ignore = "requires Node; run explicitly after setup-node in CI"]
    fn preview_create_append_and_refuse_without_rewriting() {
        let temp = std::env::temp_dir().join(format!(
            "corten-stub-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&temp).unwrap();
        let src = temp.join("views.rs");
        let js = temp.join("click_counter.js");
        fs::write(&src, STARTER).unwrap();
        let preview = generate(&src, "ClickCounter::count", false).unwrap();
        assert_eq!(preview.0, js);
        assert!(!js.exists());
        generate(&src, "ClickCounter::count", true).unwrap();
        assert_eq!(fs::read_to_string(&js).unwrap(), preview.1);
        assert!(generate(&src, "ClickCounter::count", true).is_err());
        assert_eq!(fs::read_to_string(&js).unwrap(), preview.1);
        let original = "// @ts-check\r\nthrow Error('must not run');\r\nexport function other() {}";
        fs::write(&js, original).unwrap();
        let (_, addition) = generate(&src, "ClickCounter::count", false).unwrap();
        assert_eq!(fs::read_to_string(&js).unwrap(), original);
        generate(&src, "ClickCounter::count", true).unwrap();
        assert!(!addition.replace("\r\n", "").contains('\n'));
        assert_eq!(fs::read_to_string(&js).unwrap(), format!("{original}{addition}"));
        for old in [
            "function (",
            "const count = 1;",
            "const x = 1; export {x as count};",
            "export /* keep */ // names\n * from './other.js';",
        ] {
            fs::write(&js, old).unwrap();
            assert!(generate(&src, "ClickCounter::count", true).is_err());
            assert_eq!(fs::read_to_string(&js).unwrap(), old);
        }
        fs::remove_file(js).unwrap();
        fs::remove_file(src).unwrap();
        fs::remove_dir(temp).unwrap();
    }
}
