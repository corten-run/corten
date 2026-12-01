//! A documented API can use extractors and answers from outside Corten.
#![cfg(feature = "types")]

use corten::{
    answer::{AnyInputs, Format, NotAFeed},
    extract::FromRequest,
    http::{header::CONTENT_TYPE, IntoResponse, Method, Request, Response, StatusCode},
    openapi::{Answers, Argument, Operation},
    Answer, AnyAnswer, App, Error, Media, Routes,
};
use serde_json::{json, Value};

const INPUT: &str = "text/vnd.example.label";
const OUTPUT: &str = "text/vnd.example.receipt";
const CREATED: StatusCode = StatusCode::CREATED;

struct Label(String);

impl FromRequest<()> for Label {
    type Rejection = Error;

    async fn from_request(req: Request, state: &()) -> Result<Self, Error> {
        if req.headers().get(CONTENT_TYPE).is_none_or(|value| value != INPUT) {
            return Err(Error::status(StatusCode::UNSUPPORTED_MEDIA_TYPE));
        }
        let label = String::from_request(req, state).await?;
        if label.is_empty() {
            return Err(Error::status(StatusCode::BAD_REQUEST));
        }
        Ok(Self(label))
    }
}

impl Argument for Label {
    fn describe(operation: &mut Operation<'_>) {
        operation.request_body(INPUT, json!({ "type": "string", "minLength": 1 }));
    }
}

struct Receipt(String);

impl IntoResponse for Receipt {
    fn into_response(self) -> Response {
        (CREATED, Media::new(OUTPUT, format!("received: {}", self.0))).into_response()
    }
}

impl Answer for Receipt {
    const FORMAT: Format = Format::Json;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl Answers for Receipt {
    fn describe(operation: &mut Operation<'_>) {
        operation.response_body(CREATED, "Label received", OUTPUT, json!({ "type": "string", "pattern": "^received: " }));
    }
}

#[corten::routes(api = ApiRoot, openapi = ApiDoc)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/openapi.json")]
    pub struct ApiDoc;

    #[route("/api/labels", post = receive)]
    pub struct Labels;
}

async fn receive(Label(label): Label) -> Receipt {
    Receipt(label)
}

#[tokio::test]
async fn external_media_matches_the_typed_route_and_keeps_default_failures() {
    let client = App::new(Routes::new()).api(api::api).test();
    let spec = client.get(&api::ApiDoc).await;
    assert_eq!(spec.status(), StatusCode::OK);
    let doc: Value = serde_json::from_str(spec.text()).unwrap();
    let post = &doc["paths"]["/api/labels"]["post"];

    let sent_media = INPUT;
    let receipt = client.call(Method::POST, &api::Labels).body(sent_media, "sample").await;
    assert_eq!(receipt.status(), StatusCode::CREATED);
    assert_eq!(receipt.headers()[CONTENT_TYPE], OUTPUT);
    assert_eq!(receipt.text(), "received: sample");
    let received_status = receipt.status();
    let received_media = receipt.headers()[CONTENT_TYPE].to_str().unwrap();
    assert_eq!(
        post["requestBody"],
        json!({
            "required": true,
            "content": { (sent_media): { "schema": { "type": "string", "minLength": 1 } } }
        })
    );
    assert_eq!(
        post["responses"],
        json!({
            (received_status.as_str()): {
                "description": "Label received",
                "content": { (received_media): { "schema": { "type": "string", "pattern": "^received: " } } }
            },
            "default": { "$ref": "#/components/responses/Failure" }
        })
    );

    let empty = client.call(Method::POST, &api::Labels).body(sent_media, "").await;
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

    let refused = client.call(Method::POST, &api::Labels).body("text/plain", "sample").await;
    assert_eq!(refused.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let failure_media = refused.headers()[CONTENT_TYPE].to_str().unwrap();
    assert_eq!(failure_media, "application/problem+json");
    let problem: Value = serde_json::from_str(refused.text()).unwrap();
    assert_eq!(problem["status"], refused.status().as_u16());
    assert_eq!(
        doc["components"]["responses"]["Failure"]["content"],
        json!({ (failure_media): { "schema": { "$ref": "#/components/schemas/Problem" } } })
    );
}
