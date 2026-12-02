//! Browser tests for JSON schemas: validation, completion, references, and
//! the page-wide schema registry.
//!
//!     cargo test -p monaco-wasm --target wasm32-unknown-unknown --test schema

#![cfg(target_arch = "wasm32")]

use js_sys::Promise;
use monaco_wasm::{Editor, EditorConfig, EditorError, Schema, Schemas, sys};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::{HtmlElement, window};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen(inline_js = r#"
function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
function messages(api, editor) {
  return api
    .getModelMarkers({ owner: "json", resource: editor.getModel().uri })
    .map((marker) => marker.message);
}
// Resolves with the marker messages once `done(messages)` holds, or with the
// last messages after a timeout, so failures show what was reported.
export async function markersWhen(api, editor, wantAny) {
  let last = [];
  for (let attempt = 0; attempt < 100; attempt += 1) {
    last = messages(api, editor);
    if (wantAny ? last.length > 0 : last.length === 0) {
      await sleep(200);
      return messages(api, editor);
    }
    await sleep(50);
  }
  return last;
}
// Places the cursor at the end of `line` and opens the suggest widget,
// resolving with the labels it lists.
export async function suggestions(editor, line, column) {
  editor.focus();
  editor.setPosition({ lineNumber: line, column });
  for (let attempt = 0; attempt < 100; attempt += 1) {
    editor.trigger("test", "editor.action.triggerSuggest", {});
    await sleep(100);
    const rows = [...editor.getDomNode().querySelectorAll(".suggest-widget .monaco-list-row")];
    const labels = rows.map((row) => row.getAttribute("aria-label") ?? row.textContent);
    if (labels.length > 0) {
      editor.trigger("test", "hideSuggestWidget", {});
      return labels;
    }
  }
  return [];
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = markersWhen)]
    fn markers_when(
        api: &sys::EditorApi,
        editor: &sys::StandaloneCodeEditor,
        want_any: bool,
    ) -> Promise;
    fn suggestions(editor: &sys::StandaloneCodeEditor, line: u32, column: u32) -> Promise;
}

struct Host(HtmlElement);

impl Host {
    fn new() -> Self {
        let document = window().unwrap().document().unwrap();
        let host: HtmlElement = document.create_element("div").unwrap().unchecked_into();
        host.set_attribute("style", "width: 600px; height: 300px")
            .unwrap();
        document.body().unwrap().append_child(&host).unwrap();
        Self(host)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.0.remove();
    }
}

const SERVER: &str = r#"{
  "type": "object",
  "properties": {
    "name": { "type": "string", "description": "Server name" },
    "mode": { "enum": ["fast", "safe"] }
  },
  "required": ["name"],
  "additionalProperties": false
}"#;

fn json_editor(
    host: &Host,
    text: &str,
    schemas: impl Into<Schemas>,
) -> Result<Editor, EditorError> {
    let mut config = EditorConfig::default();
    config.language = "json".into();
    config.initial_value = text.into();
    config.schemas = schemas.into();
    Editor::new(&host.0, config)
}

async fn markers(editor: &Editor, want_any: bool) -> Vec<String> {
    let raw = editor.handle().raw_editor().unwrap();
    let api = sys::editor_api().unwrap();
    let value = JsFuture::from(markers_when(&api, &raw, want_any))
        .await
        .unwrap();
    strings(value)
}

async fn suggest(editor: &Editor, line: u32, column: u32) -> Vec<String> {
    let raw = editor.handle().raw_editor().unwrap();
    strings(
        JsFuture::from(suggestions(&raw, line, column))
            .await
            .unwrap(),
    )
}

fn strings(value: JsValue) -> Vec<String> {
    js_sys::Array::from(&value)
        .iter()
        .map(|item| item.as_string().unwrap())
        .collect()
}

#[wasm_bindgen_test]
async fn schema_validates_and_can_be_replaced_or_removed() {
    let host = Host::new();
    let baseline = sys::registered_schema_count();
    let mut editor = json_editor(&host, r#"{ "mode": "slow" }"#, SERVER).unwrap();
    assert_eq!(sys::registered_schema_count(), baseline + 1);

    let found = markers(&editor, true).await;
    assert!(
        found.iter().any(|m| m.contains("name")),
        "missing required property is reported: {found:?}"
    );
    assert!(
        found.iter().any(|m| m.contains("fast")),
        "enum violation is reported: {found:?}"
    );

    let handle = editor.handle();
    handle
        .set_schemas(&r#"{ "type": "object" }"#.into())
        .unwrap();
    assert_eq!(markers(&editor, false).await, Vec::<String>::new());

    handle.set_schemas(&SERVER.into()).unwrap();
    assert!(!markers(&editor, true).await.is_empty());
    handle.set_schemas(&Schemas::default()).unwrap();
    assert_eq!(markers(&editor, false).await, Vec::<String>::new());
    assert_eq!(sys::registered_schema_count(), baseline);

    handle.set_schemas(&SERVER.into()).unwrap();
    editor.dispose().unwrap();
    assert_eq!(sys::registered_schema_count(), baseline);
}

#[wasm_bindgen_test]
async fn schema_drives_completion() {
    let host = Host::new();
    let editor = json_editor(&host, "{\n  \n}", SERVER).unwrap();
    let labels = suggest(&editor, 2, 3).await;
    assert!(
        labels.iter().any(|l| l.contains("name")) && labels.iter().any(|l| l.contains("mode")),
        "schema properties are suggested: {labels:?}"
    );
}

#[wasm_bindgen_test]
async fn editors_keep_their_own_schemas() {
    let first_host = Host::new();
    let second_host = Host::new();
    let first = json_editor(&first_host, "{}", SERVER).unwrap();
    let second = json_editor(&second_host, "{}", r#"{ "type": "object" }"#).unwrap();
    assert!(!markers(&first, true).await.is_empty());
    assert!(markers(&second, false).await.is_empty());
}

fn common() -> Schema {
    Schema::new(r#"{ "definitions": { "port": { "type": "integer", "maximum": 65535 } } }"#)
        .with_uri("https://example.com/schemas/common.json")
}

#[wasm_bindgen_test]
async fn references_resolve_without_network() {
    let mut absolute = Schemas::new(
        r#"{ "properties": { "port": { "$ref": "https://example.com/schemas/common.json#/definitions/port" } } }"#,
    );
    absolute.add(common());
    let mut relative = Schemas::new(
        Schema::new(r#"{ "properties": { "port": { "$ref": "common.json#/definitions/port" } } }"#)
            .with_uri("https://example.com/schemas/server.json"),
    );
    relative.add(common());

    for schemas in [absolute, relative] {
        let host = Host::new();
        let editor = json_editor(&host, r#"{ "port": 70000 }"#, schemas).unwrap();
        let found = markers(&editor, true).await;
        assert!(
            found.iter().any(|m| m.contains("65535")),
            "referenced definition applies: {found:?}"
        );
    }

    // Without the reference, the service reports that it cannot load it.
    let host = Host::new();
    let editor = json_editor(
        &host,
        r#"{ "port": 1 }"#,
        r#"{ "properties": { "port": { "$ref": "https://example.com/missing.json" } } }"#,
    )
    .unwrap();
    let found = markers(&editor, true).await;
    assert!(
        found.iter().any(|m| m.contains("missing.json")),
        "unresolved reference is reported: {found:?}"
    );
}

#[wasm_bindgen_test]
async fn references_may_reference_each_other() {
    let mut schemas = Schemas::new(
        Schema::new(
            r#"{ "properties": { "network": { "$ref": "network.json" } }, "required": ["network"] }"#,
        )
        .with_uri("https://example.com/schemas/deployment.json"),
    );
    schemas.extend([
        Schema::new(
            r#"{ "properties": { "port": { "$ref": "common.json#/definitions/port" }, "protocol": { "enum": ["http", "grpc"] } } }"#,
        )
        .with_uri("https://example.com/schemas/network.json"),
        common(),
    ]);
    let host = Host::new();
    let editor = json_editor(
        &host,
        r#"{ "network": { "port": 70000, "protocol": "ftp" } }"#,
        schemas,
    )
    .unwrap();
    let found = markers(&editor, true).await;
    assert!(
        found.iter().any(|m| m.contains("65535")),
        "definition two references deep applies: {found:?}"
    );
    assert!(
        found.iter().any(|m| m.contains("grpc")),
        "referenced schema applies: {found:?}"
    );
}

#[wasm_bindgen_test]
async fn references_alone_apply_to_no_document() {
    let baseline = sys::registered_schema_count();
    let host = Host::new();
    let mut schemas = Schemas::default();
    schemas.add(common());
    let editor = json_editor(&host, r#"{ "port": 70000 }"#, schemas).unwrap();
    assert_eq!(sys::registered_schema_count(), baseline + 1);
    assert!(markers(&editor, false).await.is_empty());
    drop(editor);
    assert_eq!(sys::registered_schema_count(), baseline);
}

#[wasm_bindgen_test]
async fn shared_references_are_counted_and_conflicts_rejected() {
    let baseline = sys::registered_schema_count();
    let shared = Schema::new(r#"{ "definitions": { "port": { "maximum": 10 } } }"#)
        .with_uri("https://example.com/test/shared-common.json");
    let root = |text: &str| {
        let mut schemas = Schemas::new(format!(
            r#"{{ "properties": {{ "port": {{ "$ref": "https://example.com/test/shared-common.json#/definitions/port" }} }}, "title": "{text}" }}"#
        ));
        schemas.add(shared.clone());
        schemas
    };

    let first_host = Host::new();
    let second_host = Host::new();
    let mut first = json_editor(&first_host, r#"{ "port": 11 }"#, root("first")).unwrap();
    let second = json_editor(&second_host, r#"{ "port": 11 }"#, root("second")).unwrap();
    assert_eq!(sys::registered_schema_count(), baseline + 3);

    // Same URI, different text, while the first editors are alive.
    let mut conflicting = Schemas::new("{}");
    conflicting.add(Schema::new("{}").with_uri("https://example.com/test/shared-common.json"));
    let third_host = Host::new();
    assert!(matches!(
        json_editor(&third_host, "{}", conflicting.clone()),
        Err(EditorError::InvalidOptions(_))
    ));
    assert!(matches!(
        second.handle().set_schemas(&"{ not json".into()),
        Err(EditorError::InvalidOptions(_))
    ));
    assert_eq!(
        sys::registered_schema_count(),
        baseline + 3,
        "rejections change nothing"
    );

    first.dispose().unwrap();
    assert_eq!(sys::registered_schema_count(), baseline + 2);
    let found = markers(&second, true).await;
    assert!(
        found.iter().any(|m| m.contains("10")),
        "shared reference survives the first editor: {found:?}"
    );

    // An editor may replace its own reference with new text.
    second.handle().set_schemas(&conflicting).unwrap();
    drop(second);
    assert_eq!(sys::registered_schema_count(), baseline);
}

#[wasm_bindgen_test]
fn invalid_schemas_are_rejected_before_creation() {
    let host = Host::new();
    let models = sys::editor_api().unwrap().try_get_models().unwrap().len();
    let mut missing_uri = Schemas::new("{}");
    missing_uri.add("{}");
    let mut duplicate = Schemas::new(Schema::new("{}").with_uri("urn:a"));
    duplicate.add(Schema::new("{}").with_uri("urn:a"));
    for schemas in [Schemas::from("{ not json"), missing_uri, duplicate] {
        assert!(matches!(
            json_editor(&host, "{}", schemas),
            Err(EditorError::InvalidOptions(_))
        ));
    }
    assert_eq!(
        sys::editor_api().unwrap().try_get_models().unwrap().len(),
        models,
        "no model is left behind"
    );
}
