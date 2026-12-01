//! A documented API can use extractors and answers from outside Corten.
#![cfg(feature = "types")]

use corten::{
    answer::{AnyInputs, Format, NotAFeed},
    extract::FromRequest,
    http::{header::CONTENT_TYPE, Bytes, IntoResponse, Method, Request, Response, StatusCode},
    openapi::{Answers, Argument, Operation},
    Answer, AnyAnswer, App, Media, Routes,
};
use serde_json::{json, Value};

const INPUT: &str = "text/vnd.example.label";
const MIXED_CASE_INPUT: &str = "Text/Vnd.Example.Label";
const OUTPUT: &str = "text/vnd.example.receipt";
const REJECTED_MEDIA: &str = "application/json";
const CREATED: StatusCode = StatusCode::CREATED;
const REJECTED: StatusCode = StatusCode::BAD_REQUEST;

struct Label(String);

impl FromRequest<()> for Label {
    type Rejection = Response;

    async fn from_request(req: Request, state: &()) -> Result<Self, Response> {
        let media = req.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok());
        if !media.is_some_and(|value| value.eq_ignore_ascii_case(INPUT)) {
            return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        let label = String::from_request(req, state).await.map_err(IntoResponse::into_response)?;
        if label.is_empty() {
            return Err(StatusCode::BAD_REQUEST.into_response());
        }
        Ok(Self(label))
    }
}

impl Argument for Label {
    fn describe(operation: &mut Operation<'_>) {
        operation.request_body(MIXED_CASE_INPUT, json!({ "type": "string", "minLength": 1 }));
    }
}

struct Receipt(String);

impl IntoResponse for Receipt {
    fn into_response(self) -> Response {
        if self.0 == "reject" {
            return (REJECTED, Media::new(REJECTED_MEDIA, r#"{"reason":"reserved label"}"#)).into_response();
        }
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
        operation.response_body(
            REJECTED,
            "Label rejected",
            "Application/JSON",
            json!({ "type": "object", "required": ["reason"], "properties": { "reason": { "type": "string" } } }),
        );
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

#[corten::routes(api = Root, openapi = Doc)]
mod body_on_head {
    #[route("/api")]
    pub struct Root;

    #[route("/api/openapi.json")]
    pub struct Doc;

    #[route("/api/labels", head = receipt_for_head)]
    pub struct Labels;
}

async fn receipt_for_head() -> Receipt {
    Receipt("unused".into())
}

#[test]
#[should_panic(expected = "an OpenAPI HEAD response cannot describe a body")]
fn an_explicit_head_body_is_refused_at_router_build() {
    let _ = App::new(Routes::new()).api(body_on_head::api).router();
}

#[tokio::test]
async fn external_media_matches_the_typed_route_and_keeps_default_failures() {
    let client = App::new(Routes::new()).api(api::api).test();
    let spec = client.get(&api::ApiDoc).await;
    assert_eq!(spec.status(), StatusCode::OK);
    let doc: Value = serde_json::from_str(spec.text()).unwrap();
    let post = &doc["paths"]["/api/labels"]["post"];

    let sent_media = MIXED_CASE_INPUT;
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
            "content": { (sent_media.to_ascii_lowercase()): { "schema": { "type": "string", "minLength": 1 } } }
        })
    );
    assert_eq!(post["responses"].as_object().unwrap().len(), 3);
    assert_eq!(post["responses"]["default"], json!({ "$ref": "#/components/responses/Failure" }));
    assert_eq!(
        post["responses"][received_status.as_str()],
        json!({
            "description": "Label received",
            "content": { (received_media): { "schema": { "type": "string", "pattern": "^received: " } } }
        })
    );

    let empty = client.call(Method::POST, &api::Labels).body(sent_media, "").await;
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

    for unsupported in ["text/plain", "text/vnd.example.label; charset=utf-8"] {
        let refused = client.call(Method::POST, &api::Labels).body(unsupported, "sample").await;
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
}

#[derive(corten::ToJson)]
struct ApiFailure {
    code: u16,
    message: String,
}

#[tokio::test]
async fn a_handler_and_the_framework_can_answer_the_same_error_status() {
    let app_schema = json!({ "type": "object", "required": ["reason"], "properties": { "reason": { "type": "string" } } });
    for custom_errors in [false, true] {
        let client = App::new(Routes::new())
            .api(|api| {
                let api = api::api(api);
                if custom_errors {
                    api.errors(|status, message| ApiFailure { code: status.as_u16(), message: message.into() })
                } else {
                    api
                }
            })
            .test();
        let rejected = client.call(Method::POST, &api::Labels).body(INPUT, "reject").await;
        assert_eq!(rejected.status(), REJECTED);
        assert_eq!(rejected.headers()[CONTENT_TYPE], REJECTED_MEDIA);
        assert_eq!(serde_json::from_str::<Value>(rejected.text()).unwrap(), json!({ "reason": "reserved label" }));

        let empty = client.call(Method::POST, &api::Labels).body(INPUT, "").await;
        assert_eq!(empty.status(), rejected.status());
        let failure_media = empty.headers()[CONTENT_TYPE].to_str().unwrap();
        let body: Value = serde_json::from_str(empty.text()).unwrap();

        let spec = client.get(&api::ApiDoc).await;
        let doc: Value = serde_json::from_str(spec.text()).unwrap();
        let responses = &doc["paths"]["/api/labels"]["post"]["responses"];
        assert_eq!(responses["default"], json!({ "$ref": "#/components/responses/Failure" }));
        let explicit = &responses[rejected.status().as_str()];
        assert_eq!(explicit["description"], "Label rejected");
        let framework = &doc["components"]["responses"]["Failure"]["content"];
        let content = &explicit["content"];
        if custom_errors {
            assert_eq!(failure_media, REJECTED_MEDIA);
            assert_eq!(body["code"], 400);
            assert!(body["message"].is_string());
            assert_eq!(framework, &json!({ "application/json": { "schema": {} } }));
            assert_eq!(content, &json!({ "application/json": { "schema": { "anyOf": [app_schema, {}] } } }));
        } else {
            assert_eq!(failure_media, "application/problem+json");
            assert_eq!(body["status"], 400);
            assert_eq!(content.as_object().unwrap().len(), 2);
            assert_eq!(content[REJECTED_MEDIA]["schema"], app_schema);
            assert_eq!(content[failure_media], framework[failure_media]);
        }
    }
}

#[tokio::test]
async fn the_text_reader_keeps_its_original_rejection() {
    let client = App::new(Routes::new()).api(|api| api::api(api).body_limit(8)).test();
    for (bytes, status, detail) in [
        (b"123456789".as_slice(), StatusCode::PAYLOAD_TOO_LARGE, "length limit exceeded"),
        (b"\xff".as_slice(), StatusCode::BAD_REQUEST, "didn't contain valid UTF-8"),
    ] {
        let refused = client.call(Method::POST, &api::Labels).body(INPUT, Bytes::from_static(bytes)).await;
        assert_eq!(refused.status(), status);
        assert_eq!(refused.headers()[CONTENT_TYPE], "application/problem+json");
        let problem: Value = serde_json::from_str(refused.text()).unwrap();
        assert_eq!(problem["status"], status.as_u16());
        assert!(problem["detail"].as_str().unwrap().contains(detail), "{problem}");
    }
}
