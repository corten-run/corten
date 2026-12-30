# A page that updates by itself

[Back to the start pages](README.md)

A board of notes that everyone who has it open sees change as someone writes. The server draws the
list and sends it again after each change; there is no script to write. A browser without
JavaScript gets the same page and reloads it to see more.

Add `sync` to the features of `tokio` in `Cargo.toml`, and for the test the dev-dependencies
`http-body-util = "0.1"` and `tower = { version = "0.5", features = ["util"] }`. This goes in
`src/lib.rs`, below `mod views;`, once you have [cleared the example](README.md#begin):

```rust,test_harness,edition2024
use std::{collections::HashMap, sync::Arc};

use corten::{Error, LiveResponse, LiveSince, prelude::*};
use tokio::sync::watch;

use crate::views::{Layout, Static, error_page};

/// A board as it is now. `version` goes up by one with each change.
#[derive(Clone, Default)]
struct Board {
    version: u64,
    notes: Vec<String>,
}

/// Each board in a `watch` channel, which tells every open page's stream that it changed. With a
/// database, send to the channel after the write is in.
#[derive(Clone)]
pub struct Boards(Arc<HashMap<u32, watch::Sender<Board>>>);

impl Boards {
    fn get(&self, id: u32) -> corten::Result<&watch::Sender<Board>> {
        self.0.get(&id).ok_or_else(Error::not_found)
    }
}

#[corten::routes(state = Boards)]
pub mod url {
    #[route("/boards/{id}", get = board, post = write)]
    pub struct Page { pub id: u32 }

    /// What the page listens to.
    #[route("/boards/{id}/live", get = live)]
    pub struct Live { pub id: u32 }
}

pub fn app(boards: Boards) -> App {
    App::new(url::router(boards)).assets(Static).error_page(error_page, ())
}

/// One board, number 1.
pub fn boards() -> Boards {
    Boards(Arc::new(HashMap::from([(1, watch::Sender::default())])))
}

#[derive(Fields)]
struct NoteInput {
    text: String,
}

async fn board(req: Req, State(boards): State<Boards>, Params(at): Params<url::Page>) -> HtmlResult {
    let board = boards.get(at.id)?.borrow().clone();
    let f = NoteInput::FIELDS;
    req.page(html! {
        <Layout req={&req} title="Board">
            // `since` is the version drawn here, so the stream says nothing until there is a newer one.
            <corten-live src={url::Live { id: at.id }} since={board.version}>
                <Notes notes={&board.notes} />
            </corten-live>
            <form method="post" action={&at} data-patch>
                <label>"Note " <input name={f.text} required autocomplete="off"></label>
                <button>"Add"</button>
            </form>
        </Layout>
    })
}

#[derive(Id)]
struct NotesId;

/// The part that changes. The page draws it, and the stream sends it: the browser puts what
/// arrives in place of the element with the same id.
#[component]
fn Notes(notes: &[String]) -> impl Patch {
    html! {
        <ul id={NotesId} aria-live="polite">
            for note in notes { <li>{note}</li> }
        </ul>
    }
}

async fn write(
    State(boards): State<Boards>,
    Params(at): Params<url::Page>,
    req: Req,
    Form(input): Form<NoteInput>,
) -> HtmlResult {
    let text = input.text.trim();
    if !text.is_empty() {
        boards.get(at.id)?.send_modify(|board| {
            board.version += 1;
            board.notes.push(text.to_string());
        });
    }
    req.redirect(&at)
}

/// Stays open and sends the list after each change. A board that does not exist is a 404, and the
/// browser does not ask again.
async fn live(
    State(boards): State<Boards>,
    Params(at): Params<url::Live>,
    since: LiveSince,
) -> corten::Result<LiveResponse> {
    let board = boards.get(at.id)?.subscribe();
    let version = |board: &Board| board.version;
    Ok(corten::live_watch(board, since, version, |board| Notes { notes: &board.notes }.to_html()))
}

#[tokio::test]
async fn an_open_page_gets_a_note_someone_else_wrote() {
    use corten::http::{Body, Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let boards = boards();
    let client = app(boards.clone()).test();
    assert_eq!(client.get(&url::Live { id: 2 }).await.status(), 404);

    // A stream has no end, so ask the router for it and read what comes first.
    let open = Request::get("/boards/1/live?since=0").header("host", "localhost").body(Body::empty());
    let stream = app(boards).router().oneshot(open.unwrap()).await.unwrap();
    let write = client.post(&url::Page { id: 1 }).field(NoteInput::FIELDS.text, "Buy milk");
    assert_eq!(write.await.status(), 303);
    let sent = stream.into_body().frame().await.unwrap().unwrap().into_data().unwrap();
    assert!(String::from_utf8_lossy(&sent).contains("<li>Buy milk</li>"));
}
# mod views {
#     use corten::prelude::*;
#     corten::assets::embed! { pub struct Static = "src/assets/fixture"; }
#     #[component]
#     pub fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
#         html! { <html lang={req.lang()}><head><title>{title}</title><Corten /></head><body><main>{children}</main></body></html> }
#     }
#     pub async fn error_page(failure: Failure, req: Req) -> HtmlResult {
#         let (title, text) = failure.default_text();
#         req.page(html! { <Layout req={&req} title={title}><p>{text}</p></Layout> })
#     }
# }
```

`main` serves `app(boards())`. Open `http://localhost:3000/boards/1` in two windows and add a note in
one. There is no page at `/`, so the link in `Layout` goes to `url::Page { id: 1 }`.

Everyone who opens a board's stream gets its changes: `live` does not ask who they are. To send them
only to some people, take a `Caller` there, as a page does.

After a lost connection the browser asks again by itself, with the version it last got. When it
cannot get back, `<corten-live>` says so in its `status` attribute, so the page can show it.

Each open page holds a connection, and over HTTP/1.1 a browser allows about six to a site. Put a
proxy that speaks HTTP/2 in front before many tabs use it.

More about each part:

- [A list, a form and a save that can conflict](forms.md): refuse a note with a message. This page
  leaves out a blank one and takes any length.
- [A chat or a log](../guide/live-data.md#a-chat-or-a-log): send only the new rows of a long list.
- [Connection](../guide/live-data.md#connection): say on the page that it is reconnecting.
- [Rows: feeds](../guide/live-data.md#rows-feeds): when a script needs the data, not the markup.
