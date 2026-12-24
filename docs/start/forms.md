# A list, a form and a save that can conflict

[Back to the start pages](README.md)

One small app: a list of books with filters, and a form that adds a book or edits one, refuses a
blank title, and notices when someone else saved first. It all works without JavaScript too.

Run `corten new books` and [clear its example](README.md#begin). This goes in `src/lib.rs`, below
`mod views;`:

```rust,test_harness,edition2024
use std::sync::{Arc, Mutex};

use corten::{Error, Refusal, prelude::*};

use crate::views::{Layout, Static, error_page};

/// The books. They are in memory to keep the page short; your database goes here.
#[derive(Clone, Default)]
pub struct Shelf(Arc<Mutex<Vec<Book>>>);

/// A book, and the form's fields: `Book::FIELDS.title` is the name the form and the errors use.
#[derive(Clone, Fields)]
struct Book {
    title: String,
    status: Status,
    /// One more after each save, so a save can tell which version it was made from.
    revision: u32,
}

/// The same word in an address, a form and the page: `to-read`, `read`.
#[derive(Clone, Copy, PartialEq, UrlValue)]
#[serde(rename_all = "kebab-case")]
pub enum Status { ToRead, Read }

const STATUSES: [(Status, &str); 2] = [(Status::ToRead, "To read"), (Status::Read, "Read")];

/// The list's filters. They are in its address, so a filtered list can be shared.
#[derive(Default, Route, Fields)]
#[route(query)]
pub struct Filter { pub title: Option<String>, pub status: Option<Status> }

/// Every address, with the functions that answer it.
#[corten::routes(state = Shelf)]
pub mod url {
    #[derive(Default)]
    #[route("/", get = list)]
    pub struct Home { #[route(query)] pub filter: super::Filter }

    /// Without an `id` it adds a book.
    #[route("/edit", get = edit, post = save)]
    pub struct Edit { pub id: Option<usize> }
}

pub fn app() -> App {
    App::new(url::router(Shelf::default())).assets(Static).error_page(error_page, ())
}

async fn list(req: Req, State(shelf): State<Shelf>, Params(at): Params<url::Home>) -> HtmlResult {
    let (f, filter) = (Filter::FIELDS, &at.filter);
    let title = filter.title.as_deref().unwrap_or_default();
    let mut found: Vec<(usize, Book)> = shelf.0.lock().unwrap().iter().cloned().enumerate().collect();
    found.retain(|(_, book)| {
        book.title.contains(title) && filter.status.is_none_or(|status| status == book.status)
    });
    let notice = req.notice(); // what `redirect_with_notice` below said: a `Notice`, drawn as it is
    req.page(html! {
        <Layout req={&req} title="Books">
            if let Some(notice) = notice { <p role="status">{notice}</p> }
            // `autocomplete="off"`: after Back, the controls show what the address says.
            <form method="get" action={url::Home::default()} autocomplete="off">
                <label>"Title " <input type="search" name={f.title} value={title}></label>
                <label>"Status " <select name={f.status}>
                    <option value="">"Any"</option>
                    <Options chosen={filter.status} />
                </select></label>
                <button>"Show"</button>
            </form>
            <ul>for (id, book) in &found {
                <li><a href={url::Edit { id: Some(*id) }}>{&book.title}</a></li>
            }</ul>
            <a href={url::Edit { id: None }}>"Add a book"</a>
        </Layout>
    })
}

#[component]
fn Options(chosen: Option<Status>) -> impl Render {
    html! { for (status, label) in STATUSES {
        <option value={status} selected={chosen == Some(status)}>{label}</option>
    } }
}

async fn edit(req: Req, State(shelf): State<Shelf>, Params(at): Params<url::Edit>) -> HtmlResult {
    let book = match at.id {
        // No such book: the error page, with a 404.
        Some(id) => shelf.0.lock().unwrap().get(id).cloned().ok_or_else(Error::not_found)?,
        None => Book { title: String::new(), status: Status::ToRead, revision: 0 },
    };
    req.page(edit_page(&req, at.id, &book, &Errors::new()))
}

async fn save(req: Req, State(shelf): State<Shelf>, Params(at): Params<url::Edit>, Form(book): Form<Book>) -> HtmlResult {
    let mut errors = Errors::new();
    if book.title.trim().is_empty() {
        errors.add(Book::FIELDS.title, "Enter a title."); // a 422, shown by `e.message`
    } else if !shelf.save(at.id, &book)? {
        let why = "Someone saved this book after you opened it. Open it again to see their changes.";
        errors.refuse(Refusal::Conflict, why); // a 409, shown by `form_message`
    }
    if errors.is_empty() {
        return req.redirect_with_notice(&url::Home::default(), "The book was saved.");
    }
    // The form again, with what was typed: in its place, or in a whole page without JavaScript.
    let form = BookForm { id: at.id, book: &book, errors: &errors };
    req.invalid(&errors, form, || async { req.page(edit_page(&req, at.id, &book, &errors)) }).await
}

impl Shelf {
    /// False when the book changed since the form was drawn. Compare and write in one step: in SQL,
    /// `UPDATE .. WHERE id = ? AND revision = ?`, and look at how many rows changed.
    fn save(&self, id: Option<usize>, new: &Book) -> corten::Result<bool> {
        let mut books = self.0.lock().unwrap();
        let Some(id) = id else {
            books.push(new.clone());
            return Ok(true);
        };
        let book = books.get_mut(id).ok_or_else(Error::not_found)?;
        let same = book.revision == new.revision;
        if same {
            *book = Book { revision: new.revision + 1, ..new.clone() };
        }
        Ok(same)
    }
}

fn edit_page<'a>(req: &'a Req, id: Option<usize>, book: &'a Book, errors: &'a Errors) -> impl Document + 'a {
    html! { <Layout req={req} title="A book"><BookForm id={id} book={book} errors={errors} /></Layout> }
}

#[derive(Id)]
struct BookFormId;

/// `impl Patch`: an answer can be the form alone, which the browser puts where its id is.
#[component]
fn BookForm(id: Option<usize>, book: &Book, errors: &Errors) -> impl Patch {
    let (f, e) = (Book::FIELDS, errors.within(BookFormId));
    html! {
        <form id={BookFormId} method="post" action={url::Edit { id }} data-patch>
            <input type="hidden" name={f.revision} value={book.revision}>
            <label for={e.id(f.title)}>"Title"</label>
            <input {..e.control(f.title)} value={&book.title}>
            {e.message(f.title)}
            <label for={e.id(f.status)}>"Status"</label>
            <select {..e.control(f.status)}><Options chosen={Some(book.status)} /></select>
            {errors.form_message()}
            <button>"Save"</button>
        </form>
    }
}

#[tokio::test]
async fn a_book_is_added_found_and_saved_once() {
    let (app, f) = (app().test(), Book::FIELDS);
    let save = |id, title| {
        app.post(&url::Edit { id }).field(f.title, title).field(f.status, Status::Read).field(f.revision, 0)
    };
    assert_eq!(save(None, " ").await.status(), 422);
    assert_eq!(save(None, "Dune").await.status(), 303);
    let filter = Filter { title: Some("Dun".into()), status: None };
    assert!(app.get(&url::Home { filter }).await.text().contains("Dune"));
    assert_eq!(save(Some(0), "Dune 2").await.status(), 303);
    assert_eq!(save(Some(0), "Dune 3").await.status(), 409); // made from the version before Dune 2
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

More about each part:

- [Forms](../guide/requests-and-forms.md#forms): numbers, dates, checkboxes, groups and rows of
  fields, and `SubmitKey`, with which a post that is sent twice writes once.
- [Filters and lists that grow](../guide/requests-and-forms.md#filters-and-lists-that-grow): apply a
  filter as it changes, and load more rows.
- [Views](../guide/views.md#what-markup-takes-and-what-it-borrows): what to write when the compiler
  says "moved" or "captures lifetime" about an `html!`.
- [Testing an app](../guide/app.md#testing-an-app).
