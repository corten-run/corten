//! A documented API can use extractors and answers from outside Corten.
#![cfg(feature = "types")]

use corten::{
    answer::{AnyInputs, Format, NotAFeed},
    extract::FromRequest,
    http::{header::CONTENT_TYPE, Bytes, HeaderValue, IntoResponse, Method, Request, Response, StatusCode},
    json::schema::{Generator, ToJsonSchema},
    openapi::{Answers, Argument, Operation},
    Answer, AnyAnswer, App, Json, JsonError, Media, Relay, Routes, ToJson,
};
use serde_json::{json, Value};

const INPUT: &str = "text/vnd.example.label";
const MIXED_CASE_INPUT: &str = "Text/Vnd.Example.Label";
const OUTPUT: &str = "text/vnd.example.receipt";
const REJECTED_MEDIA: &str = "application/vnd.example.rejected+json";
const JSON: &str = "application/json";
const PROBLEM: &str = "application/problem+json";
const CREATED: StatusCode = StatusCode::CREATED;
const REJECTED: StatusCode = StatusCode::BAD_REQUEST;
const INVALID: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

fn label_schema() -> Value {
    json!({
        "$id": "https://example.test/schema/label",
        "$defs": { "Label": { "type": "string", "minLength": 1 } },
        "$ref": "#/$defs/Label"
    })
}

fn receipt_schema() -> Value {
    json!({
        "allOf": [{
            "$id": "https://example.test/schema/receipt",
            "$defs": { "Receipt": { "type": "string", "pattern": "^received: " } },
            "$ref": "#/$defs/Receipt"
        }]
    })
}

fn refusal_schema() -> Value {
    json!({ "type": "object", "required": ["reason"], "properties": { "reason": { "type": "string" } } })
}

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
        operation.request_body(MIXED_CASE_INPUT, label_schema());
    }
}

struct Receipt(String);

impl IntoResponse for Receipt {
    fn into_response(self) -> Response {
        match self.0.as_str() {
            "reject" => (REJECTED, Media::new(REJECTED_MEDIA, r#"{"reason":"reserved label"}"#)).into_response(),
            "invalid" => (INVALID, Media::new(JSON, r#"{"reason":"invalid label"}"#)).into_response(),
            _ => (CREATED, Media::new(OUTPUT, format!("received: {}", self.0))).into_response(),
        }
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
        operation.response_body(CREATED, "Label received", OUTPUT, receipt_schema());
        operation.response_body(REJECTED, "Label rejected", REJECTED_MEDIA, refusal_schema());
        operation.response_body(INVALID, "Invalid label", "Application/JSON", refusal_schema());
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

    #[route("/api/relayed-labels", post = receive_or_relay)]
    pub struct RelayedLabels;

    #[route("/api/leaf", post = echo_leaf)]
    pub struct EchoLeaf;
}

#[derive(corten::FromJson)]
struct LeafInput {
    value: String,
}

struct Leaf {
    value: String,
}

impl ToJson for Leaf {
    fn write_json(&self, out: &mut Vec<u8>) {
        serde_json::to_writer(out, &json!({ "value": self.value })).unwrap();
    }
}

impl ToJsonSchema for Leaf {
    fn json_schema(generator: &mut Generator) -> Value {
        generator.define::<Self>(
            false,
            "Leaf",
            |_| json!({ "type": "object", "properties": { "value": { "type": "string" } }, "required": ["value"] }),
        );
        let mut schema = json!({ "$ref": "#/$defs/Leaf" });
        // Handwritten schemas can resolve a literal reference before OpenAPI emits it.
        schema["type"] = generator.resolve(&schema)["type"].clone();
        schema
    }
}

async fn echo_leaf(Json(input): Json<LeafInput>) -> Json<Leaf> {
    Json(Leaf { value: input.value })
}

async fn receive(Label(label): Label) -> Result<Receipt, JsonError> {
    if label == "own" {
        return Err(Json(OwnFailure { message: "own error" }).with_status(REJECTED).into());
    }
    Ok(Receipt(label))
}

#[derive(corten::ToJson)]
struct OwnFailure {
    message: &'static str,
}

struct LocalOrRelay(Result<Receipt, Relay>);

impl IntoResponse for LocalOrRelay {
    fn into_response(self) -> Response {
        self.0.into_response()
    }
}

impl Answer for LocalOrRelay {
    const FORMAT: Format = Format::Json;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl Answers for LocalOrRelay {
    fn describe(operation: &mut Operation<'_>) {
        Relay::describe(operation);
        Receipt::describe(operation);
    }
}

async fn receive_or_relay(Label(label): Label) -> LocalOrRelay {
    let media = match label.as_str() {
        "relay" => REJECTED_MEDIA,
        "relay-problem" => PROBLEM,
        _ => return LocalOrRelay(Ok(Receipt(label))),
    };
    let headers = [(CONTENT_TYPE, HeaderValue::from_static(media))].into_iter().collect();
    LocalOrRelay(Err(Relay::new(REJECTED, headers, r#"{"from":"upstream"}"#.into())))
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
            "content": { (sent_media.to_ascii_lowercase()): { "schema": label_schema() } }
        })
    );
    assert_eq!(post["responses"].as_object().unwrap().len(), 4);
    assert_eq!(post["responses"]["default"], json!({ "$ref": "#/components/responses/FailureOrJson" }));
    assert_eq!(
        post["responses"][received_status.as_str()],
        json!({
            "description": "Label received",
            "content": { (received_media): { "schema": receipt_schema() } }
        })
    );

    let generated = &doc["paths"]["/api/leaf"]["post"];
    assert_eq!(generated["requestBody"]["content"][JSON]["schema"], json!({ "$ref": "#/components/schemas/LeafInput" }));
    assert_eq!(
        generated["responses"]["200"]["content"][JSON]["schema"],
        json!({ "$ref": "#/components/schemas/Leaf", "type": "object" })
    );
    for name in ["Leaf", "LeafInput"] {
        assert_eq!(doc["components"]["schemas"][name]["properties"]["value"]["type"], "string");
    }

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

        let own = client.call(Method::POST, &api::Labels).body(INPUT, "own").await;
        assert_eq!(own.status(), rejected.status());
        assert_eq!(own.headers()[CONTENT_TYPE], JSON);
        assert_eq!(serde_json::from_str::<Value>(own.text()).unwrap(), json!({ "message": "own error" }));

        let empty = client.call(Method::POST, &api::Labels).body(INPUT, "").await;
        assert_eq!(empty.status(), rejected.status());
        let failure_media = empty.headers()[CONTENT_TYPE].to_str().unwrap();
        let body: Value = serde_json::from_str(empty.text()).unwrap();

        let spec = client.get(&api::ApiDoc).await;
        let doc: Value = serde_json::from_str(spec.text()).unwrap();
        let responses = &doc["paths"]["/api/labels"]["post"]["responses"];
        assert_eq!(responses["default"], json!({ "$ref": "#/components/responses/FailureOrJson" }));
        let explicit = &responses[rejected.status().as_str()];
        assert_eq!(explicit["description"], "Label rejected");
        let fallback = &doc["components"]["responses"]["FailureOrJson"]["content"];
        let content = &explicit["content"];
        if custom_errors {
            assert_eq!(failure_media, JSON);
            assert_eq!(body["code"], 400);
            assert!(body["message"].is_string());
        } else {
            assert_eq!(failure_media, "application/problem+json");
            assert_eq!(body["status"], 400);
        }
        assert_eq!(content.as_object().unwrap().len(), if custom_errors { 2 } else { 3 });
        assert_eq!(content[REJECTED_MEDIA]["schema"], refusal_schema());
        assert_eq!(content[JSON], json!({ "schema": {} }));
        assert_eq!(content[failure_media], fallback[failure_media]);

        let invalid = client.call(Method::POST, &api::Labels).body(INPUT, "invalid").await;
        assert_eq!(invalid.status(), INVALID);
        assert_eq!(invalid.headers()[CONTENT_TYPE], JSON);
        assert_eq!(serde_json::from_str::<Value>(invalid.text()).unwrap(), json!({ "reason": "invalid label" }));
        assert_eq!(responses[invalid.status().as_str()]["content"][JSON]["schema"], json!({ "anyOf": [refusal_schema(), {}] }));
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

#[tokio::test]
async fn a_relay_can_use_the_same_media_type_as_an_explicit_error() {
    let client = App::new(Routes::new()).api(api::api).test();
    let local = client.call(Method::POST, &api::RelayedLabels).body(INPUT, "reject").await;
    let relayed = client.call(Method::POST, &api::RelayedLabels).body(INPUT, "relay").await;
    assert_eq!(local.status(), REJECTED);
    assert_eq!(relayed.status(), local.status());
    assert_eq!(local.headers()[CONTENT_TYPE], REJECTED_MEDIA);
    assert_eq!(relayed.headers()[CONTENT_TYPE], REJECTED_MEDIA);
    assert_eq!(relayed.text(), r#"{"from":"upstream"}"#);

    let relayed_problem = client.call(Method::POST, &api::RelayedLabels).body(INPUT, "relay-problem").await;
    assert_eq!(relayed_problem.status(), local.status());
    assert_eq!(relayed_problem.headers()[CONTENT_TYPE], PROBLEM);
    assert_eq!(relayed_problem.text(), r#"{"from":"upstream"}"#);

    let spec = client.get(&api::ApiDoc).await;
    let doc: Value = serde_json::from_str(spec.text()).unwrap();
    let responses = &doc["paths"]["/api/relayed-labels"]["post"]["responses"];
    assert_eq!(responses["default"], json!({ "$ref": "#/components/responses/FailureOrAny" }));
    let content = &responses[relayed.status().as_str()]["content"];
    let fallback = &doc["components"]["responses"]["FailureOrAny"]["content"];
    let problem_schema = json!({ "$ref": "#/components/schemas/Problem" });
    assert_eq!(fallback[PROBLEM]["schema"], problem_schema);
    assert_eq!(fallback["*/*"]["schema"], json!({}));
    assert_eq!(content["*/*"], fallback["*/*"]);
    assert_eq!(content[PROBLEM]["schema"], json!({ "anyOf": [problem_schema, {}] }));
    assert_eq!(content[REJECTED_MEDIA]["schema"], json!({ "anyOf": [refusal_schema(), {}] }));
}
