//! server-tower, server-router: Corten's connection with no `App` around it, as
//! `Server::serve_on` serves it. `server-tower` is a tower service of the probe's own, which
//! reads nothing of the request and answers `ok` to any: what it counts is the connection.
//! `server-router` is the `api` configuration's routes taken out of their app with
//! `App::router`, so `GET /baseline11` is counted against the same routes served as an app.
use corten::http::{Request, Response};
use std::convert::Infallible;
use std::task::{Context, Poll};

#[derive(Clone)]
struct Tower;

impl tower_service::Service<Request> for Tower {
    type Response = Response;
    type Error = Infallible;
    type Future = std::future::Ready<Result<Response, Infallible>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _: Request) -> Self::Future {
        std::future::ready(Ok(Response::new("ok".into())))
    }
}

pub async fn serve(port: u16, configuration: &str) -> Result<(), Box<dyn std::error::Error>> {
    // A `Server` has no `App::own_http1` to turn: the probe's switch only says what this build
    // was asked for, and refuses what it would refuse of an app.
    let (_, own) = crate::switched(corten::App::new(corten::Routes::new()), crate::own_http1()?)?;
    let listener = crate::listen(port, configuration, own, false)?;
    let (server, stop) = (corten::Server::default(), corten::shutdown_signal());
    if configuration == "server-tower" {
        return Ok(server.serve_on(vec![listener], Tower, stop).await?);
    }
    let router = corten::App::new(corten::Routes::new()).api(crate::url::api).router();
    Ok(server.serve_on(vec![listener], router, stop).await?)
}
