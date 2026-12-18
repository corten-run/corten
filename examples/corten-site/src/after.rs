//! After the layers, still in the steel: what Corten fits and what it does not, what it is
//! against the reader's other choices, how to start, and the order its values are decided in.
use corten::prelude::*;

use crate::{
    code::{Code, Lang},
    links,
};

/// Where the commands are, for the links that say "get started".
#[derive(Id)]
pub struct StartId;

/// The README's quick start: each command, and what the README says beside it.
pub const START: [(&str, &str); 5] = [
    ("cargo install corten-cli", "or cargo binstall corten-cli, for the prebuilt binary"),
    ("npm install --global typescript", "needs Node.js; corten check needs TypeScript 6.0 or later"),
    ("corten new my-app", ""),
    ("cd my-app", ""),
    ("corten dev", "serves http://localhost:3000 and reloads on save"),
];

/// The same start from a checkout of the repository, which is what this page describes.
const CHECKOUT: &str = "git clone https://github.com/corten-run/corten
cargo install --path corten/crates/corten-cli
corten new my-app --corten-path corten
cd my-app
corten dev
";

const FITS: &str = "Stores, marketplaces, dashboards, rich editing and live content, for teams that want Rust on the server and the platform's JavaScript in the browser.";
const ELSEWHERE: &str = "Offline-first data, server-side TSX or React components, static sites, or a framework that also supplies the data layer, jobs and mail.";
const LIMITS: &str =
    "Corten speaks HTTP/1.1; older browsers load pages in full, a native shell is planned. The API will change before 1.0.";

/// The README's order for when two values conflict, first deciding.
const ORDER: [(&str, &str); 4] = [
    ("Correctness, security, privacy and reliability", "Unsafe behavior is never kept for speed."),
    ("Performance at the user's end", "Measure before and after."),
    ("Compile-time safety, and one way to do each thing", "Prefer what the compiler can catch."),
    ("Developer convenience", "Prefer the clearer correct implementation."),
];

/// The quick start as a reader types it: each command, with the README's note after it.
fn start() -> String {
    let mut text = String::new();
    for (command, note) in START {
        text.push_str(command);
        if !note.is_empty() {
            text.push_str("  # ");
            text.push_str(note);
        }
        text.push('\n');
    }
    text
}

#[component(css)]
pub fn After() -> impl Render {
    let start = start();
    html! {
        <section class={Fit}>
            <h2 class={Statement}>"Use it where the user's wait is the cost"</h2>
            <div class={Columns}>
                <div class={Column}>
                    <h3 class={Sub}>"Built for"</h3>
                    <p class={List}>{FITS}</p>
                </div>
                <div class={(Column, Away)}>
                    <h3 class={Sub}>"Look elsewhere for"</h3>
                    <p class={List}>{ELSEWHERE}</p>
                </div>
                <div class={(Column, Away)}>
                    <h3 class={Sub}>"Limits today"</h3>
                    <p class={List}>{LIMITS}</p>
                </div>
            </div>
            <h3 class={Against}>"Against what you would pick instead"</h3>
            <p class={Others}>
                "Corten keeps HTML-first pages and the platform's JavaScript while adding typed routes, patches, live streams and production defaults. "
                "In the latest Catalog Page run, Corten served more pages a second than axum with Maud at 64 users, from memory and over HTTP. "
                <a href={links::repository()}>"The README compares the alternatives."</a>
            </p>
        </section>
        <section id={StartId} class={Start}>
            <h2 class={Statement}>"Five commands to a running app"</h2>
            <div class={Begin}>
                <div class={Blocks}>
                    <Code file="" lang={Lang::Shell} source={&start} />
                    <p class={Kept}>
                        "This page describes the main branch, which can be ahead of the latest release. To run what you read here, build from a checkout:"
                    </p>
                    <Code file="from a checkout" lang={Lang::Shell} source={CHECKOUT} />
                </div>
                <div class={Words}>
                    <p>
                        "You need Rust, a C compiler for the starter app's compression, and Node.js with TypeScript for corten check. "
                        <code>"corten new"</code> " writes the app, tests and Dockerfile; the "
                        <a href={links::getting_started()}>"getting started guide"</a> " has the details."
                    </p>
                    <p>"Corten is usable and tested; the " <a href={links::changelog()}>"changelog"</a> " lists each release."</p>
                    <p class={Ways}>
                        <a href={links::getting_started()} class={Way}>"Read the getting started guide"</a>
                        <a href={links::repository()} class={Way}>"Open the repository"</a>
                    </p>
                    <p class={Next}>
                        "Try the examples above, then read the " <a href={links::deploying()}>"deploying guide"</a>
                        " before serving anyone."
                    </p>
                </div>
            </div>
        </section>
        <section class={Decided}>
            <h2 class={Statement}>"When two values conflict, this order decides"</h2>
            <ol class={Order}>
                for (value, why) in ORDER {
                    <li class={Rank}>
                        <h3 class={Value}>{value}</h3>
                        <p>{why}</p>
                    </li>
                }
            </ol>
            <p class={Proof}>"Every pull request is reviewed against these values, in this order, before it merges."</p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_start_is_the_readmes() {
        let readme = include_str!("../../../README.md");
        for (command, note) in START {
            let line = readme.lines().find(|line| line.starts_with(command));
            let line = line.unwrap_or_else(|| panic!("the README's quick start has no line: {command}"));
            assert!(line.ends_with(note), "the README says something else beside {command}: {line}");
        }
        assert!(start().starts_with("cargo install corten-cli  # or cargo binstall"));
    }
}
