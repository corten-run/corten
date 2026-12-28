// relay: a page route that answers with another server's answer (`Relay`), as an app moved onto
// Corten a path at a time does: it reads the visitor's address with `ClientIp`, writes it in the
// headers it would pass on, and gives back an answer. No other server is asked: the answer is made
// here, and says the address that was written, so the count is Corten's work around a relay.
use corten::{
    http::{header, Body, HeaderMap, HeaderValue, Request, StatusCode},
    prelude::*,
    ClientIp, Relay,
};

#[corten::routes]
mod url {
    #[route("/old", get = crate::relay::pass_on)]
    pub struct Old;
}

pub async fn pass_on(ClientIp(client): ClientIp, request: Request) -> corten::Result<Relay> {
    let mut sent = request.into_parts().0.headers;
    sent.insert("x-forwarded-for", HeaderValue::try_from(client.to_string())?);
    let body = Body::from(sent["x-forwarded-for"].as_bytes().to_vec());
    let mut answered = HeaderMap::new();
    answered.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    Ok(Relay::new(StatusCode::OK, answered, body))
}

pub fn app() -> App {
    App::new(url::router())
}
