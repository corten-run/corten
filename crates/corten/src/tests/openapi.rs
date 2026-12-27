//! An API's OpenAPI document (`crate::openapi`): several routes modules in one, and the schemas an
//! app gives itself. What each type is described as is tested beside the module.

use serde_json::{json, Value};

use crate::{http::StatusCode, App, JsonResult, Params, Routes};

#[derive(crate::json::ToJson)]
struct Price {
    lowest: String,
}

#[crate::routes(api = ApiRoot, openapi = ApiDoc)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/openapi.json")]
    pub struct ApiDoc;

    #[route("/api/price", get = price)]
    pub struct Lowest;
}

async fn price() -> JsonResult<Price> {
    unimplemented!("only described")
}

async fn document(app: App) -> Value {
    let answer = app.test().get(&api::ApiDoc).await;
    assert_eq!(answer.status(), StatusCode::OK);
    serde_json::from_str(answer.text()).expect("the document is JSON")
}
/// A second module of the API, in its document.
#[crate::routes(api = super::api::ApiRoot, openapi = super::api::ApiDoc)]
mod more {
    #[route("/api/more/{id}", get = more_of, post = more_made)]
    pub struct More {
        pub id: u32,
    }
}

/// A route whose handler passes the request on, in the API's document.
#[crate::routes(api = super::api::ApiRoot, openapi = super::api::ApiDoc)]
mod passed_on {
    #[route("/api/old", post = pass_on)]
    pub struct Old;
}

async fn pass_on(_: crate::RelayRequest) -> crate::Result<crate::Relay> {
    unimplemented!("only described")
}

/// Another, in no document.
#[crate::routes(api = super::api::ApiRoot)]
mod unsaid {
    #[route("/api/unsaid", get = unsaid_one)]
    pub struct Unsaid;
}

async fn unsaid_one() -> &'static str {
    ""
}

async fn more_of(_: Params<more::More>) -> JsonResult<Price> {
    unimplemented!("only described")
}

async fn more_made(_: Params<more::More>, _: Tree) -> Made {
    unimplemented!("only described")
}

/// A body whose schema refers to itself, to a definition of its own and to the document's.
struct Tree;

fn tree() -> Value {
    json!({
        "type": "object",
        "properties": {
            "of": { "type": "array", "items": { "$ref": "#" } },
            "status": { "$ref": "#/$defs/a~1b%20{c}" },
            "price": { "$ref": "#/components/schemas/Price" },
            "default": { "$ref": "#/$defs/a~1b%20{c}", "default": { "$ref": "#" } },
            "apart": { "$id": "https://example.test/apart", "$ref": "#/$defs/X", "$defs": { "X": {} } },
        },
        "$defs": { "a/b {c}": { "type": "string" } },
    })
}

impl crate::extract::FromRequest<()> for Tree {
    type Rejection = crate::response::Response;
    async fn from_request(_: crate::http::Request, _: &()) -> Result<Self, Self::Rejection> {
        unimplemented!("only described")
    }
}

impl crate::openapi::Argument for Tree {
    fn describe(operation: &mut crate::openapi::Operation<'_>) {
        operation.request_body("application/vnd.example.tree+json", tree());
    }
}

struct Made;

impl crate::response::IntoResponse for Made {
    fn into_response(self) -> crate::response::Response {
        unimplemented!("only described")
    }
}

impl crate::Answer for Made {
    const FORMAT: crate::answer::Format = crate::answer::Format::Json;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::AnyAnswer;
}

impl crate::openapi::Answers for Made {
    fn describe(operation: &mut crate::openapi::Operation<'_>) {
        operation.response_body(StatusCode::CREATED, "Made", "application/json", tree());
        // The API's own failure has this media type too, so the schema is one of two there.
        operation.response_body(StatusCode::CONFLICT, "Taken", "application/problem+json", tree());
    }
}

/// Every `$ref` of a document that a `$id` around it does not claim, with what it points at.
fn refs<'a>(at: &'a Value, doc: &'a Value, out: &mut Vec<(&'a str, Option<&'a Value>)>) {
    match at {
        Value::Object(map) if !map.contains_key("$id") => {
            for (key, value) in map {
                match value {
                    Value::String(target) if key == "$ref" => {
                        let pointer = target.strip_prefix('#').expect("a reference into the document");
                        let pointer = percent_encoding::percent_decode_str(pointer).decode_utf8().unwrap();
                        out.push((target, doc.pointer(&pointer)));
                    }
                    _ => refs(value, doc, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| refs(item, doc, out)),
        _ => {}
    }
}

/// A second routes module of an API names the first one's document by its path, and its
/// operations are in it, whichever module is added first.
#[tokio::test]
async fn an_api_s_other_modules_add_to_its_document() {
    let alone = document(App::new(Routes::new()).api(api::api)).await;
    for doc in [
        document(App::new(Routes::new()).api(|routes| more::api(api::api(routes)))).await,
        document(App::new(Routes::new()).api(|routes| api::api(more::api(routes)))).await,
    ] {
        let paths = doc["paths"].as_object().unwrap();
        assert_eq!(paths.len(), alone["paths"].as_object().unwrap().len() + 1);
        assert_eq!(paths["/api/more/{id}"]["get"]["operationId"], "more_of");
        assert_eq!(
            paths["/api/more/{id}"]["get"]["responses"]["200"]["content"]["application/json"]["schema"],
            json!({ "$ref": "#/components/schemas/Price" })
        );
        for (path, operations) in alone["paths"].as_object().unwrap() {
            assert_eq!(&paths[path], operations, "{path}");
        }
    }
}

/// A handler that takes the request to pass on is documented, its body as any content.
#[tokio::test]
async fn a_relay_s_request_is_described_as_any_body() {
    let doc = document(App::new(Routes::new()).api(|routes| passed_on::api(api::api(routes)))).await;
    let post = &doc["paths"]["/api/old"]["post"];
    assert_eq!(post["requestBody"]["content"], json!({ "*/*": { "schema": {} } }));
    assert!(post["responses"]["2XX"].is_object(), "{post}");
}

/// A module whose routes go in a document the API does not serve does not start.
#[test]
fn a_module_that_names_a_document_the_api_does_not_serve_does_not_start() {
    let built = std::panic::catch_unwind(|| App::new(Routes::new()).api(more::api).router());
    let message = built.expect_err("the router does not build").downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("/api/openapi.json") && message.contains("the API serves none"), "{message}");
}

/// A module that names no document is said at startup, once, and only where the API has one.
#[cfg(all(debug_assertions, any(feature = "log", feature = "agent")))]
#[test]
fn a_module_left_out_of_the_document_is_said_at_startup() {
    let said = |app: fn() -> App| {
        let lines = crate::tests::Lines(Default::default());
        {
            let _log = crate::tests::log_to(&lines);
            app().router();
        }
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        text.lines().filter(|line| line.contains("not in the OpenAPI document")).map(str::to_owned).collect::<Vec<_>>()
    };
    let one = said(|| App::new(Routes::new()).api(|routes| unsaid::api(more::api(api::api(routes)))));
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].contains("tests::openapi::unsaid are not") && one[0].contains("/api/openapi.json"), "{one:?}");
    assert!(said(|| App::new(Routes::new()).api(unsaid::api)).is_empty());
    assert!(said(|| App::new(Routes::new()).api(|routes| more::api(api::api(routes)))).is_empty());
}

/// A schema an app gives a body refers to itself where the document has it; a reference to the
/// document's own schemas, one inside a schema with an `$id` and data that looks like one stay.
#[tokio::test]
async fn a_supplied_schema_s_references_point_at_it_in_the_document() {
    let doc = document(App::new(Routes::new()).api(|routes| more::api(api::api(routes)))).await;
    let post = &doc["paths"]["/api/more/{id}"]["post"];
    let bodies = [
        ("requestBody", &post["requestBody"]["content"]["application/vnd.example.tree+json"]["schema"]),
        ("created", &post["responses"]["201"]["content"]["application/json"]["schema"]),
        ("conflict", &post["responses"]["409"]["content"]["application/problem+json"]["schema"]["anyOf"][0]),
    ];
    for (body, schema) in bodies {
        let mut found = Vec::new();
        refs(&schema["properties"]["of"], &doc, &mut found);
        refs(&schema["properties"]["status"], &doc, &mut found);
        refs(&schema["properties"]["price"], &doc, &mut found);
        let found: Vec<_> = found.into_iter().map(|(_, at)| at).collect();
        let price = &doc["components"]["schemas"]["Price"];
        assert_eq!(found, [Some(schema), Some(&json!({ "type": "string" })), Some(price)], "{body}");
        let properties = &schema["properties"];
        assert_eq!(properties["default"]["$ref"], properties["status"]["$ref"], "{body}: a property named default is a schema");
        assert_eq!(properties["default"]["default"], json!({ "$ref": "#" }), "{body}: a default is data");
        assert_eq!(properties["apart"], tree()["properties"]["apart"], "{body}: read from its own $id");
    }
    assert_eq!(
        bodies[1].1["properties"]["of"]["items"]["$ref"],
        "#/paths/~1api~1more~1%7Bid%7D/post/responses/201/content/application~1json/schema"
    );
    // Nothing else in the document points nowhere either.
    for part in ["paths", "components"] {
        let mut found = Vec::new();
        refs(&doc[part], &doc, &mut found);
        let lost: Vec<_> = found.iter().filter(|(target, at)| at.is_none() && *target != "#").map(|(target, _)| target).collect();
        assert!(lost.is_empty(), "{lost:?}");
    }
}
