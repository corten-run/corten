# Sign-in with a session in SQLite

[Back to the start pages](README.md)

Accounts and sessions in a SQLite database, a page only someone signed in can see, and a sign-in
that goes on to the page they wanted. [Pages for members](members.md) builds on it.

The app needs two more crates: `sqlx` for the database, `argon2` to hash passwords.

```toml
argon2 = { version = "0.5", features = ["std"] }
sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio", "sqlite"] }
```

SQLx builds its own SQLite into the app, a release affected by
[RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html): a database file and its
`-wal` file crafted by someone else can make queries return stale memory. This app opens only its
own database. Do not open one a user uploads or another party could write
([Choice 51](../design.md#choice-msrv)).

The database holds password hashes and sessions, so keep it out of git and out of an image: add the
line `/.data` to `.gitignore` and `.data` to `.dockerignore`. `corten dev` does not watch a
directory whose name starts with a dot, so a sign-in does not rebuild the app. `src/main.rs`:

```rust,ignore
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let database = match std::env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(_) => {
            std::fs::create_dir_all(".data")?;
            "sqlite:.data/app.db?mode=rwc".to_string()
        }
    };
    let db = my_app::open(&database).await.map_err(std::io::Error::other)?;
    // `cargo run -- ada@example.com` reads a password, adds the account and stops.
    if let Some(email) = std::env::args().nth(1) {
        println!("Password for {email}:");
        let password = std::io::stdin().lines().next().transpose()?.unwrap_or_default();
        return my_app::add_user(&db, &email, &password).await.map_err(std::io::Error::other);
    }
    corten::serve(my_app::app(db)).await
}
```

In production set `DATABASE_URL` to a file on a disk that outlives the server, such as
`sqlite:/app/data/app.db?mode=rwc` on a volume the server's user may write to. Keep it on a local
disk, since the write-ahead log this page uses does not work over a network file system.

To back it up while the app runs, use `VACUUM INTO 'copy.db'` or the `.backup` command of `sqlite3`.
A copy of `app.db` alone misses the changes that are still in `app.db-wal` beside it.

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

Everything else goes in `src/lib.rs`, below `mod password;` and `mod views;`, once you have
[cleared the example](README.md#begin):

```rust,test_harness,edition2024
use std::time::Duration;

use corten::{
    Local,
    http::{HeaderMap, Method, request::Parts},
    prelude::*,
    security::{Nonce, cookie::{self, SetCookie}},
};
use sqlx::{SqlitePool, sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions}};

use crate::views::{Layout, Static, error_page};

const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY, email TEXT UNIQUE, password TEXT);
    CREATE TABLE IF NOT EXISTS sessions (token TEXT PRIMARY KEY, user INTEGER, until INTEGER);";
const MONTH: i64 = 30 * 24 * 60 * 60;

pub async fn open(database: &str) -> sqlx::Result<SqlitePool> {
    // One request writes at a time. The others wait up to 30 seconds, each with a connection of the
    // pool, and a page can be read meanwhile if the pool has one left.
    let options = database
        .parse::<SqliteConnectOptions>()?
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(30));
    // Without these two limits the pool keeps its connections and starts no sweep to close them:
    // SQLx 0.8's sweep can spin.
    let pool = SqlitePoolOptions::new().idle_timeout(None).max_lifetime(None);
    let db = pool.connect_with(options).await?;
    sqlx::raw_sql(TABLES).execute(&db).await?;
    Ok(db)
}

pub async fn add_user(db: &SqlitePool, email: &str, password: &str) -> sqlx::Result<()> {
    let sql = "INSERT INTO users (email, password) VALUES (?, ?)";
    sqlx::query(sql).bind(email).bind(password::hash(password)).execute(db).await.map(drop)
}

pub fn app(db: SqlitePool) -> App {
    App::new(url::router(db)).assets(Static).error_page(error_page, ())
}

#[corten::routes(state = SqlitePool)]
pub mod url {
    #[route("/", get = home)]
    pub struct Home;

    #[route("/account", get = account)]
    pub struct Account { pub tab: Option<u32> }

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
        let at = parts.uri.path_and_query().map(|at| at.as_str());
        let next = at.filter(|_| parts.method == Method::GET);
        Err(Refused::sign_in(&url::SignIn { next }))
    }
}

/// For everyone: an `Option` of the caller sends no one to sign in.
async fn home(req: Req, viewer: Option<Caller<Viewer>>) -> HtmlResult {
    let name = viewer.as_ref().map_or("a guest", |viewer| &viewer.email);
    req.page(html! {
        <Layout req={&req} title="Home">
            <p>"Hello, "{name}"."</p>
            <a href={url::Account { tab: None }}>"Your account"</a>
        </Layout>
    })
}

/// Only for someone signed in. Anyone else goes to sign in first and then comes here.
async fn account(req: Req, Caller(viewer): Caller<Viewer>) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Account">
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
    headers: HeaderMap,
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
    // The session this browser had, and everyone's that have run out.
    let old = cookie::get(&headers, "session").unwrap_or_default();
    let sql = "DELETE FROM sessions WHERE token = ? OR until <= unixepoch()";
    sqlx::query(sql).bind(old).execute(&db).await?;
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

fn sign_in_view(req: &Req, next: Option<&str>, email: &str, errors: &Errors) -> impl Document {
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
    add_user(&db, "ada@example.com", "tea").await.unwrap();
    let (app, f) = (app(db).test(), Credentials::FIELDS);
    let account = url::Account { tab: Some(2) };
    let sent = app.get(&account).await;
    assert_eq!(sent.location().unwrap().to_string(), "/sign-in?next=%2Faccount%3Ftab%3D2");
    let sign_in = |password, next| {
        let at = url::SignIn { next: Some(next) };
        app.post(&at).field(f.email, "ada@example.com").field(f.password, password)
    };
    assert_eq!(sign_in("coffee", "/account").await.status(), 422);
    let signed_in = sign_in("tea", "/account?tab=2").await;
    assert_eq!(signed_in.location().unwrap().to_string(), "/account?tab=2");
    let session = signed_in.cookie("session").unwrap();
    let page = app.get(&account).cookie("session", session).await;
    assert!(page.text().contains("ada@example.com"));
    // Another site is not followed, and signing in again ends the session before.
    let elsewhere = sign_in("tea", "//evil.example").cookie("session", session).await;
    assert_eq!(elsewhere.location().unwrap().to_string(), "/");
    assert_eq!(app.get(&account).cookie("session", session).await.status(), 303);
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

There is no sign-up here. Add the first person with `cargo run -- ada@example.com`, and then sign in.
CI runs the test with a stand-in for `src/password.rs`. That file and `src/main.rs` are the only
Rust on these pages that it does not compile.

Before real people use it, add two limits. Corten sets neither; `Refused::too_many` is the answer
for both:

- How often a password can be tried, for each account and address
  ([Who is asking](../guide/app.md#who-is-asking), item 7). auction-room, below, has one.
- How many passwords are hashed at once. Each takes about 19 MiB while it runs, so 64 sign-ins at
  once need over 1 GiB. A `tokio::sync::Semaphore` in `src/password.rs` can count them; move its
  permit into `check`, which goes on when the browser has left.

Consider keeping a hash of the token in `sessions` rather than the token, so a copy of the database
signs no one in.

More about each part:

- [Who is asking](../guide/app.md#who-is-asking): every answer an `Identify` can give, and pages that
  show a guest something else (`Option<Caller<Viewer>>`).
- [auction-room](../../examples/auction-room): a whole app with sessions in SQLite, a role and limits.
