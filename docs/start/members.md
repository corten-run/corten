# Pages for members of a team

[Back to the start pages](README.md)

Pages under `/teams/{team}` that only members of that team can open, and a page there that only its
owners can. It builds on [the sign-in page](sign-in.md): `Viewer` is who is signed in there, and its
`TABLES` gets this table too:

```sql
CREATE TABLE IF NOT EXISTS members (team TEXT, user INTEGER, owner INTEGER, PRIMARY KEY (team, user));
```

Add `percent-encoding = "2"` to the dependencies. It decodes the team's name in the address.

A part of the app with a rule of its own is an area: a routes module with `area = ` the route its
addresses start with and `caller = ` who may come in. A handler in it that does not take that
caller does not compile, so a page added later cannot forget to ask. Add this to that page's
`src/lib.rs`, with this `app` in place of its own:

```rust,test_harness,edition2024
use percent_encoding::percent_decode_str;

# use corten::{http::request::Parts, prelude::*, security::cookie};
# use sqlx::SqlitePool;
# use views::{Layout, Static, error_page};
pub fn app(db: SqlitePool) -> App {
    App::new(url::router(db.clone()))
        .assets(Static)
        .error_page(error_page, ())
        .area(|area| owners::area(teams::area(area, db.clone()), db.clone()))
}

#[corten::routes(state = SqlitePool, area = Teams, caller = Member)]
pub mod teams {
    /// The start of the area's addresses. It names no handler, so there is no page at `/teams`.
    #[route("/teams")]
    pub struct Teams;

    #[route("/teams/{team}", get = board)]
    pub struct Board<'a> { pub team: &'a str }
}

/// The same area, for its owners alone.
#[corten::routes(state = SqlitePool, area = super::teams::Teams, caller = Owner)]
pub mod owners {
    #[route("/teams/{team}/settings", get = settings)]
    pub struct Settings<'a> { pub team: &'a str }
}

/// A member of the team the address names. `team` is the name that was checked: a handler in this
/// area loads with it, and never with a name it reads from the address again.
#[derive(Clone, Hash)]
pub struct Member { email: String, team: String, owner: bool }

impl Identify<SqlitePool> for Member {
    async fn identify(parts: &Parts, db: &SqlitePool) -> Result<Self, Refused> {
        // Someone who is not signed in is sent to sign in, as `Viewer` says.
        let Caller(viewer) = Caller::<Viewer>::find(parts, db).await?;
        // Every address in the area is `/teams/{team}/..`. The name is escaped there (`a b` is
        // `a%20b`), so decode it: another team can be called `a%20b`.
        let team = parts.uri.path().split('/').nth(2).unwrap_or_default();
        let Ok(team) = percent_decode_str(team).decode_utf8() else { return Err(Refused::forbidden()) };
        let sql = "SELECT owner FROM members WHERE team = ? AND user = ?";
        let found = sqlx::query_scalar(sql).bind(&*team).bind(viewer.id).fetch_optional(db).await;
        match found.map_err(Refused::unavailable)? {
            Some(owner) => Ok(Member { email: viewer.email, team: team.into_owned(), owner }),
            // The same answer for a team that does not exist, so an address tells a stranger nothing.
            None => Err(Refused::forbidden()),
        }
    }
}

#[derive(Clone, Hash)]
pub struct Owner(Member);

impl Identify<SqlitePool> for Owner {
    async fn identify(parts: &Parts, db: &SqlitePool) -> Result<Self, Refused> {
        let Caller(member) = Caller::<Member>::find(parts, db).await?;
        if member.owner { Ok(Owner(member)) } else { Err(Refused::forbidden()) }
    }
}

async fn board(req: Req, Caller(member): Caller<Member>, Params(_): Params<teams::Board<'_>>) -> HtmlResult {
    let member = &member; // the title and the markup both use it
    req.page(html! {
        <Layout req={&req} title={&member.team}>
            <p>"Hello, "{&member.email}</p>
            if member.owner { <a href={owners::Settings { team: &member.team }}>"Settings"</a> }
        </Layout>
    })
}

async fn settings(req: Req, Caller(Owner(member)): Caller<Owner>, Params(_): Params<owners::Settings<'_>>) -> HtmlResult {
    req.page(html! { <Layout req={&req} title="Settings"><h1>{&member.team}" settings"</h1></Layout> })
}

#[tokio::test]
async fn a_team_is_for_its_members() {
    let db = open("sqlite::memory:").await.unwrap();
    let ada = "INSERT INTO users VALUES (1, 'ada@example.com', '');
        INSERT INTO sessions VALUES ('abc', 1, unixepoch() + 60);
        INSERT INTO members VALUES ('blue', 1, 0), ('green', 1, 1), ('café crew', 1, 0), ('a%20b', 1, 0);";
    sqlx::raw_sql(ada).execute(&db).await.unwrap();
    let app = app(db).test();
    assert_eq!(app.get(&teams::Board { team: "blue" }).await.status(), 303); // to sign in
    let expected = [
        ("blue", 200, 403),
        ("green", 200, 200),
        ("red", 403, 403),
        ("café crew", 200, 403), // `/teams/caf%C3%A9%20crew`
        ("a%20b", 200, 403),     // `/teams/a%2520b`
        ("a b", 403, 403),       // `/teams/a%20b`: not the team called `a%20b`
    ];
    for (team, board, settings) in expected {
        let answer = app.get(&teams::Board { team }).cookie("session", "abc").await;
        assert_eq!(answer.status(), board, "{team}");
        let answer = app.get(&owners::Settings { team }).cookie("session", "abc").await;
        assert_eq!(answer.status(), settings, "{team}");
    }
}
# #[corten::routes(state = SqlitePool)]
# pub mod url { #[route("/sign-in", get = sign_in_page)] pub struct SignIn; }
# async fn sign_in_page(req: Req) -> HtmlResult { req.page(html! { <Layout req={&req} title="Sign in"><p></p></Layout> }) }
# #[derive(Clone, Hash)]
# pub struct Viewer { pub id: i64, pub email: String }
# impl Identify<SqlitePool> for Viewer {
#     async fn identify(parts: &Parts, db: &SqlitePool) -> Result<Self, Refused> {
#         let token = cookie::get(&parts.headers, "session").unwrap_or_default();
#         let sql = "SELECT id, email FROM sessions JOIN users ON id = user WHERE token = ?";
#         let found: Option<(i64, String)> = sqlx::query_as(sql).bind(token).fetch_optional(db).await.map_err(Refused::unavailable)?;
#         found.map(|(id, email)| Viewer { id, email }).ok_or_else(|| Refused::sign_in(&url::SignIn))
#     }
# }
# async fn open(database: &str) -> sqlx::Result<SqlitePool> {
#     let db = SqlitePool::connect(database).await?;
#     let tables = "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT, password TEXT);
#         CREATE TABLE sessions (token TEXT, user INTEGER, until INTEGER);
#         CREATE TABLE members (team TEXT, user INTEGER, owner INTEGER);";
#     sqlx::raw_sql(tables).execute(&db).await?;
#     Ok(db)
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

`Params(_)` is there because a handler has to take its route's parameters. The team is in them too,
but use `member.team`: what was checked is then always what is loaded.

A rule about one record (only its author may edit a note) needs the record, so it goes in the
handler that loads it: `Err(Refused::forbidden())?`.

More about each part:

- [Areas](../guide/app.md#areas): a stylesheet, a deadline or a security policy of their own.
- [Who is asking](../guide/app.md#who-is-asking): what each refusal answers.
