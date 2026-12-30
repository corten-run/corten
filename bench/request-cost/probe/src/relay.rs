// relay: a page route that answers with another server's answer (`Relay`), as an app moved onto
// Corten a path at a time does: it reads the visitor's address with `ClientIp`, writes it in the
// headers it would pass on, and gives back an answer. No other server is asked: the answer is made
// here, and says the address that was written, so the count is Corten's work around a relay.
//
// Beside it, a relay that says `unchecked_origin` where the commit's Corten has the word, and is the
// same route without it elsewhere (build.rs). Its answer says the cookie it was given to pass on.
#[cfg(corten_relay_request)]
use corten::RelayRequest;
use corten::{
    http::{header, Body, HeaderMap, HeaderValue, Request, StatusCode},
    prelude::*,
    ClientIp, Relay,
};

#[cfg(corten_unchecked_origin)]
#[corten::routes]
mod url {
    #[route("/old", get = crate::relay::pass_on)]
    pub struct Old;

    #[route("/left/{*rest}", any = crate::relay::leave, unchecked_origin)]
    pub struct Left<'a> {
        pub rest: &'a str,
    }
}

#[cfg(not(corten_unchecked_origin))]
#[corten::routes]
mod url {
    #[route("/old", get = crate::relay::pass_on)]
    pub struct Old;

    #[route("/left/{*rest}", any = crate::relay::leave)]
    pub struct Left<'a> {
        pub rest: &'a str,
    }
}

pub async fn pass_on(ClientIp(client): ClientIp, request: Request) -> corten::Result<Relay> {
    let mut sent = request.into_parts().0.headers;
    sent.insert("x-forwarded-for", HeaderValue::try_from(client.to_string())?);
    let body = Body::from(sent["x-forwarded-for"].as_bytes().to_vec());
    let mut answered = HeaderMap::new();
    answered.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    Ok(Relay::new(StatusCode::OK, answered, body))
}

#[cfg(corten_relay_request)]
pub async fn leave(_: Params<url::Left<'_>>, request: RelayRequest) -> corten::Result<Relay> {
    left_to(request.headers)
}

#[cfg(not(corten_relay_request))]
pub async fn leave(_: Params<url::Left<'_>>, request: Request) -> corten::Result<Relay> {
    left_to(request.into_parts().0.headers)
}

fn left_to(sent: HeaderMap) -> corten::Result<Relay> {
    let body = Body::from(sent[header::COOKIE].as_bytes().to_vec());
    let mut answered = HeaderMap::new();
    answered.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    Ok(Relay::new(StatusCode::OK, answered, body))
}

pub fn app() -> App {
    App::new(url::router())
}
