use monaco_yaml::Yaml;
use monaco_yew::{Modules, MonacoEditor, Schema, Schemas};
use yew::prelude::*;

/// The service schema references a shared definition by URI. Nothing is
/// downloaded: the referenced schema is supplied alongside.
const SERVICE: &str = r#"{
  "type": "object",
  "properties": {
    "name": { "type": "string", "description": "Service name" },
    "enabled": { "type": "boolean" },
    "mode": { "enum": ["fast", "safe"], "description": "Processing mode" },
    "port": { "$ref": "common.json#/definitions/port" },
    "items": { "type": "array", "items": { "type": "string" } }
  },
  "required": ["name"],
  "additionalProperties": false
}"#;

const COMMON: &str = r#"{
  "definitions": {
    "port": { "type": "integer", "minimum": 1, "maximum": 65535, "description": "TCP port" }
  }
}"#;

fn schemas() -> Schemas {
    let mut schemas =
        Schemas::new(Schema::new(SERVICE).with_uri("https://example.com/schemas/service.json"));
    schemas.add(Schema::new(COMMON).with_uri("https://example.com/schemas/common.json"));
    schemas
}

#[function_component(App)]
fn app() -> Html {
    html! {
        <main>
            <h1>{"YAML module"}</h1>
            <p>{"Edit the YAML to see validation, completion (Ctrl+Space), and hover information from its schema."}</p>
            <MonacoEditor language="yaml" modules={Modules::from([Yaml])} schemas={schemas()}
                initial_value={"name: demo\nenabled: true\nitems: [one, two]\n"} />
        </main>
    }
}
fn main() {
    yew::Renderer::<App>::new().render();
}
