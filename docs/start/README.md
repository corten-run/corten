# Start here

[Back to the guides](../../README.md#documentation)

Each page here is one small app, complete enough to run, with a test. CI runs each page's test, so
its app works with this version of Corten. Take the one nearest to what you are building.

## Begin

Run `corten new my-app` ([Getting started](../guide/getting-started.md)). It writes a small example;
to build something of your own, clear it:

1. In `src/lib.rs`, keep only the comment at the top and `mod views;`.
2. In `src/views.rs`, keep `Static`, `Layout` and `error_page`, and delete `home`, `ClickCounter`,
   `Greeting` and `GreetingId`. Change `use crate::{GreetForm, url};` to `use crate::url;`, and keep
   the other `use` line. The link in `Layout`'s header goes to `url::Home`: write the route it
   should go to, as `url::Home::default()` for a route with fields.
3. Delete `src/click_counter.css` and `src/click_counter.js`.
4. Paste the page's code, but leave out the lines that start with `#` and a space, such as
   `# mod views {`. They let CI compile the page by itself, in place of code your app has already,
   such as `src/views.rs`. A line such as `#[derive(Clone)]` has no space after the `#`: keep it.
5. Run `corten fmt`, since the pages put more on a line than rustfmt does. If the page added a crate
   or a feature, run `cargo build`, which writes it to `Cargo.lock`. Then `corten check` passes.

`src/main.rs` calls `app()`; where a page's `app` takes something, such as a token, pass it there.

## A page for each kind of app

| To build | Read |
|---|---|
| A list with filters, a form with errors, a save two people can make at once | [A list, a form and a save that can conflict](forms.md) |
| Accounts, sign-in and sign-out | [Sign-in with a session in SQLite](sign-in.md) |
| Pages for the members of a team, or for some of them | [Pages for members of a team](members.md) |
| An API for a mobile app or a partner, and tools for an AI assistant | [A JSON API with tokens, OpenAPI and MCP tools](api.md) |
| A page that changes while it is open | [A page that updates by itself](live.md) |

The guides say everything about each subject, so look things up there rather than read them through:

| To do | Read |
|---|---|
| Write markup, a component, a link or a translated text | [Views](../guide/views.md) |
| Understand "moved", "borrowed" or "captures lifetime" about an `html!` | [What markup takes and what it borrows](../guide/views.md#what-markup-takes-and-what-it-borrows) |
| Read a number, a date, a checkbox, a file or rows of fields | [Forms](../guide/requests-and-forms.md#forms) |
| Make a write that is sent twice happen once | [Forms](../guide/requests-and-forms.md#forms), `SubmitKey` |
| Run something in the browser | [Scripts](../guide/scripts.md) |
| Style a component, or start from styled ones | [Styles](../guide/styles.md), [The UI kit](../guide/kit.md) |
| Let a CDN keep a page | [Caching](../guide/app.md#caching) |
| Run work outside a request, or on a schedule | [Tasks](../guide/app.md#tasks) |
| Change the error page | [Error pages](../guide/app.md#error-pages) |
| Test a page or a form | [Testing an app](../guide/app.md#testing-an-app) |
| Put it on a server | [Deploying](../guide/deploy.md) |
