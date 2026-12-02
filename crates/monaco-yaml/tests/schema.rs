//! YAML follows the page's schema registry: validation, completion,
//! references, and language switches.

#![cfg(target_arch = "wasm32")]

use js_sys::{Array, Promise};
use monaco_wasm::{Editor, EditorConfig, Schema, Schemas, sys};
use monaco_yaml::Yaml;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::{HtmlElement, window};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen(inline_js = r#"
function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
function messages(api, editor, owner) {
  return api
    .getModelMarkers({ owner, resource: editor.getModel().uri })
    .map((marker) => marker.message);
}
export async function markersWhen(api, editor, owner, wantAny) {
  let last = [];
  for (let attempt = 0; attempt < 200; attempt += 1) {
    last = messages(api, editor, owner);
    if (wantAny ? last.length > 0 : last.length === 0) {
      await sleep(200);
      return messages(api, editor, owner);
    }
    await sleep(50);
  }
  return last;
}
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
        owner: &str,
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
    "mode": { "enum": ["fast", "safe"] },
    "port": { "$ref": "common.json#/definitions/port" }
  },
  "required": ["name"]
}"#;

fn schemas() -> Schemas {
    let mut schemas =
        Schemas::new(Schema::new(SERVER).with_uri("https://example.com/schemas/server.json"));
    schemas.add(
        Schema::new(r#"{ "definitions": { "port": { "type": "integer", "maximum": 65535 } } }"#)
            .with_uri("https://example.com/schemas/common.json"),
    );
    schemas
}

fn editor(host: &Host, language: &str, text: &str) -> Editor {
    let mut config = EditorConfig::default();
    config.modules = Yaml.into();
    config.language = language.into();
    config.initial_value = text.into();
    config.schemas = schemas();
    Editor::new(&host.0, config).unwrap()
}

async fn markers(editor: &Editor, owner: &str, want_any: bool) -> Vec<String> {
    let raw = editor.handle().raw_editor().unwrap();
    let api = sys::editor_api().unwrap();
    strings(
        JsFuture::from(markers_when(&api, &raw, owner, want_any))
            .await
            .unwrap(),
    )
}

fn strings(value: JsValue) -> Vec<String> {
    Array::from(&value)
        .iter()
        .map(|item| item.as_string().unwrap())
        .collect()
}

#[wasm_bindgen_test]
async fn yaml_validates_against_schema_and_references() {
    let host = Host::new();
    let editor = editor(&host, "yaml", "mode: slow\nport: 70000\n");
    let found = markers(&editor, "yaml", true).await;
    assert!(
        found.iter().any(|m| m.contains("name")),
        "missing property: {found:?}"
    );
    assert!(
        found.iter().any(|m| m.contains("fast")),
        "enum violation: {found:?}"
    );
    assert!(
        found.iter().any(|m| m.contains("65535")),
        "referenced definition: {found:?}"
    );

    editor
        .handle()
        .replace_document("name: web\nmode: fast\nport: 8080\n")
        .unwrap();
    assert_eq!(markers(&editor, "yaml", false).await, Vec::<String>::new());

    editor.handle().replace_document("mode: slow\n").unwrap();
    assert!(!markers(&editor, "yaml", true).await.is_empty());
    editor.handle().set_schemas(&Schemas::default()).unwrap();
    assert_eq!(markers(&editor, "yaml", false).await, Vec::<String>::new());
}

#[wasm_bindgen_test]
async fn yaml_completes_schema_properties() {
    let host = Host::new();
    let editor = editor(&host, "yaml", "name: web\n");
    let raw = editor.handle().raw_editor().unwrap();
    let labels = strings(JsFuture::from(suggestions(&raw, 2, 1)).await.unwrap());
    assert!(
        labels.iter().any(|l| l.contains("mode")) && labels.iter().any(|l| l.contains("port")),
        "schema properties are suggested: {labels:?}"
    );
}

#[wasm_bindgen_test]
async fn schema_follows_the_editor_across_languages() {
    let host = Host::new();
    let editor = editor(&host, "json", r#"{ "mode": "slow" }"#);
    assert!(!markers(&editor, "json", true).await.is_empty());
    editor.handle().set_language("yaml").unwrap();
    editor.handle().replace_document("mode: slow\n").unwrap();
    let found = markers(&editor, "yaml", true).await;
    assert!(
        found.iter().any(|m| m.contains("fast")),
        "YAML uses the same schema: {found:?}"
    );
}
