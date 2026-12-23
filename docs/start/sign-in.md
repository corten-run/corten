# Sign-in with a session in SQLite

[Back to the start pages](README.md)

Accounts and sessions in a SQLite database, a page only someone signed in can see, and a sign-in
that goes on to the page they wanted. [Pages for members](members.md) builds on it.

The app needs two more crates: `sqlx` for the database, `argon2` to hash passwords.

```toml
argon2 = { version = "0.5", features = ["std"] }
sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio", "sqlite"] }
```

Checking a password is slow on purpose, so `src/password.rs` does it away from the threads that
answer requests. An address with no account takes as long, so the time does not give it away:

```rust,ignore
use std::sync::LazyLock;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{SaltString, rand_core::OsRng};

/// What to keep in `users` for a new account.
pub fn hash(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(password.as_bytes(), &salt).expect("a valid salt").to_string()
}

/// Compared with when there is no such account. The answer is no, whatever was typed.
static NOBODY: LazyLock<String> = LazyLock::new(|| hash("nobody"));

pub async fn matches(password: String, hash: Option<String>) -> corten::Result<bool> {
    let check = move || {
        let known = hash.is_some();
        let hash = hash.unwrap_or_else(|| NOBODY.clone());
        let matches = PasswordHash::new(&hash)
            .is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok());
        known && matches
    };
    Ok(tokio::task::spawn_blocking(check).await?)
}
```

The rest goes in `src/lib.rs`, below `mod password;` and `mod views;`, once you have
[cleared the example](README.md#begin):

```rust,test_harness,edition2024
use corten::{
    Local,
    http::{HeaderMap, Method, request::Parts},
    prelude::*,
    security::{Nonce, cookie::{self, SetCookie}},
};
use sqlx::SqlitePool;

use crate::views::{Layout, Static, error_page};

const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY, email TEXT UNIQUE, password TEXT);
    CREATE TABLE IF NOT EXISTS sessions (token TEXT PRIMARY KEY, user INTEGER, until INTEGER);";
const MONTH: i64 = 30 * 24 * 60 * 60;

/// In `main`: `let db = my_app::open("sqlite:app.db?mode=rwc").await.map_err(std::io::Error::other)?;`
/// and then `corten::serve(my_app::app(db)).await`.
pub async fn open(database: &str) -> sqlx::Result<SqlitePool> {
    let db = SqlitePool::connect(database).await?;
    sqlx::raw_sql(TABLES).execute(&db).await?;
    Ok(db)
}

pub fn app(db: SqlitePool) -> App {
    App::new(url::router(db)).assets(Static).error_page(error_page, ())
}

#[corten::routes(state = SqlitePool)]
pub mod url {
    #[route("/", get = home)]
    pub struct Home;

    /// `next` is where to go afterwards.
    #[route("/sign-in", get = sign_in_page, post = sign_in)]
    pub struct SignIn<'a> { pub next: Option<&'a str> }

    #[route("/sign-out", post = sign_out)]
    pub struct SignOut;
}

/// Someone signed in. A handler that takes `Caller<Viewer>` runs for no one else.
#[derive(Clone, Hash)]
pub struct Viewer { pub id: i64, pub email: String }

impl Identify<SqlitePool> for Viewer {
    async fn identify(parts: &Parts, db: &SqlitePool) -> Result<Self, Refused> {
        let token = cookie::get(&parts.headers, "session").unwrap_or_default();
        let sql = "SELECT users.id, email FROM sessions JOIN users ON users.id = user
            WHERE token = ? AND until > unixepoch()";
        let found = sqlx::query_as(sql).bind(token).fetch_optional(db).await;
        // A database that does not answer is a 503: no one is asked to sign in again for it.
        if let Some((id, email)) = found.map_err(Refused::unavailable)? {
            return Ok(Viewer { id, email });
        }
        // A page is come back to afterwards. A post is not: its address may have no page.
        let next = (parts.method == Method::GET).then_some(parts.uri.path());
        Err(Refused::sign_in(&url::SignIn { next }))
    }
}

async fn home(req: Req, Caller(viewer): Caller<Viewer>) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Home">
            <p>"Signed in as "{&viewer.email}</p>
            <form method="post" action={url::SignOut}><button>"Sign out"</button></form>
        </Layout>
    })
}

#[derive(Fields)]
struct Credentials { email: String, password: String }

async fn sign_in_page(req: Req, Params(at): Params<url::SignIn<'_>>) -> HtmlResult {
    req.page(sign_in_view(&req, at.next.as_deref(), "", &Errors::new()))
}

async fn sign_in(
    req: Req,
    State(db): State<SqlitePool>,
    Params(at): Params<url::SignIn<'_>>,
    Form(input): Form<Credentials>,
) -> HtmlResult {
    let sql = "SELECT id, password FROM users WHERE email = ?";
    let user: Option<(i64, String)> = sqlx::query_as(sql).bind(&input.email).fetch_optional(&db).await?;
    let (id, hash) = user.unzip();
    let next = at.next.as_deref();
    if !password::matches(input.password, hash).await? {
        let mut errors = Errors::new();
        errors.add_form("The email address or the password is wrong.");
        let form = SignInForm { next, email: &input.email, errors: &errors };
        let page = || async { req.page(sign_in_view(&req, next, &input.email, &errors)) };
        return req.invalid(&errors, form, page).await;
    }
    let token = Nonce::generate().0.to_string(); // 128 random bits, new for each sign-in
    let sql = "INSERT INTO sessions (token, user, until) VALUES (?, ?, unixepoch() + ?)";
    sqlx::query(sql).bind(&token).bind(id).bind(MONTH).execute(&db).await?;
    // Anyone can write an address, so `next` is followed only to a page of this app.
    let next = next.and_then(Local::parse).filter(|next| req.serves(next));
    let answer = match next {
        Some(next) => req.redirect(&next)?,
        None => req.redirect(&url::Home)?,
    };
    Ok(answer.with_cookie(SetCookie::new("session", &token).max_age(MONTH)))
}

async fn sign_out(req: Req, State(db): State<SqlitePool>, headers: HeaderMap) -> HtmlResult {
    let token = cookie::get(&headers, "session").unwrap_or_default();
    sqlx::query("DELETE FROM sessions WHERE token = ?").bind(token).execute(&db).await?;
    Ok(req.redirect(&url::SignIn { next: None })?.with_cookie(SetCookie::remove("session")))
}

fn sign_in_view<'a>(req: &'a Req, next: Option<&'a str>, email: &'a str, errors: &'a Errors) -> impl Document + 'a {
    html! { <Layout req={req} title="Sign in"><SignInForm next={next} email={email} errors={errors} /></Layout> }
}

#[derive(Id)]
struct SignInFormId;

#[component]
fn SignInForm(next: Option<&str>, email: &str, errors: &Errors) -> impl Patch {
    let (f, e) = (Credentials::FIELDS, errors.within(SignInFormId));
    html! {
        <form id={SignInFormId} method="post" action={url::SignIn { next }} data-patch>
            {errors.form_message()}
            <label for={e.id(f.email)}>"Email"</label>
            <input type="email" {..e.control(f.email)} value={email} autocomplete="username" required>
            <label for={e.id(f.password)}>"Password"</label>
            <input type="password" {..e.control(f.password)} autocomplete="current-password" required>
            <button>"Sign in"</button>
        </form>
    }
}

#[tokio::test]
async fn signing_in_goes_on_to_the_page_that_was_wanted() {
    let db = open("sqlite::memory:").await.unwrap();
    let ada = "INSERT INTO users VALUES (1, 'ada@example.com', ?)";
    sqlx::query(ada).bind(password::hash("tea")).execute(&db).await.unwrap();
    let (app, f) = (app(db).test(), Credentials::FIELDS);
    assert_eq!(app.get(&url::Home).await.location().unwrap().to_string(), "/sign-in?next=%2F");
    let sign_in = |password| {
        let at = url::SignIn { next: Some("/") };
        app.post(&at).field(f.email, "ada@example.com").field(f.password, password)
    };
    assert_eq!(sign_in("coffee").await.status(), 422);
    let signed_in = sign_in("tea").await;
    assert_eq!(signed_in.location().unwrap().to_string(), "/");
    let session = signed_in.cookie("session").unwrap();
    assert!(app.get(&url::Home).cookie("session", session).await.text().contains("ada@example.com"));
}
# mod password { // in place of the one above, so this page is tested without `argon2`
#     pub async fn matches(password: String, hash: Option<String>) -> corten::Result<bool> {
#         Ok(hash == Some(self::hash(&password)))
#     }
#     pub fn hash(password: &str) -> String { format!("hash of {password}") }
# }
# mod views {
#     use corten::prelude::*;
#     corten::assets::embed! { pub struct Static = "static"; }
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

There is no sign-up here: an account is a row in `users` with `password::hash(..)`, as the test adds.
CI runs that test with a stand-in for `src/password.rs`, the one block of these pages it does not
compile.

Before real people use it, limit how often a password can be tried, for each account and address
(`Refused::too_many`), and consider keeping a hash of the token in `sessions` rather than the token,
so a copy of the database signs no one in.

More about each part:

- [Who is asking](../guide/app.md#who-is-asking): every answer an `Identify` can give, and pages that
  show a guest something else (`Option<Caller<Viewer>>`).
- [auction-room](../../examples/auction-room): a whole app with sessions in SQLite, a role and limits.
