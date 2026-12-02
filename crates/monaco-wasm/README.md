# monaco-wasm

The [Monaco editor](https://microsoft.github.io/monaco-editor/) for Rust/WASM applications, with
the editor runtime, its stylesheet, and the editor and JSON workers bundled in the crate. Add a
Cargo dependency: there is no npm install, CDN, or worker configuration.

This is the framework-free core. For components, see
[`monaco-yew`](https://crates.io/crates/monaco-yew),
[`monaco-leptos`](https://crates.io/crates/monaco-leptos), and
[`monaco-dioxus`](https://crates.io/crates/monaco-dioxus); for YAML,
[`monaco-yaml`](https://crates.io/crates/monaco-yaml).
[Live demos](https://ctron.github.io/monaco-wasm/).

```toml
[dependencies]
monaco-wasm = "0.3"
```

```rust
use monaco_wasm::{Editor, EditorConfig, EditorError};
use web_sys::HtmlElement;

fn mount_editor(host: &HtmlElement) -> Result<Editor, EditorError> {
    let mut config = EditorConfig::default();
    config.initial_value = "{\n  \"enabled\": true\n}".into();
    config.language = "json".into();
    Editor::new(host, config)
}
// Keep the returned Editor alive; dropping it disposes the editor.
```

A complete example: [`wasm-basic`](https://github.com/ctron/monaco-wasm/tree/main/examples/wasm-basic).

## JSON Schema

Give an editor JSON Schemas to get completion, hover documentation, and validation. It works for
JSON out of the box and for YAML with the `monaco-yaml` module, and keeps applying when the
editor's language changes. Set `EditorConfig::schemas` or call `EditorHandle::set_schemas`; the
components take a `schemas` prop. The default is empty: no schema.

```rust
use monaco_wasm::{EditorConfig, Schemas};

const SCHEMA: &str = r#"{
  "type": "object",
  "properties": { "mode": { "enum": ["fast", "safe"] } },
  "required": ["mode"]
}"#;

let mut config = EditorConfig::default();
config.language = "json".into();
config.schemas = Schemas::from(SCHEMA);
```

`Schemas::new(root)` takes the schema that applies to the document. Schemas it points at with
`$ref` are added with `add` (or `extend`), each under the URI it is referenced by, and may
reference each other. They are resolved within the editor's schemas; nothing is downloaded:

```rust
use monaco_wasm::{Schema, Schemas};

let mut schemas = Schemas::new(
    Schema::new(r#"{ "properties": { "network": { "$ref": "network.json" } } }"#)
        .with_uri("https://example.com/schemas/deployment.json"),
);
schemas.add(
    Schema::new(r#"{ "properties": { "port": { "$ref": "common.json#/definitions/port" } } }"#)
        .with_uri("https://example.com/schemas/network.json"),
);
schemas.add(
    Schema::new(r#"{ "definitions": { "port": { "type": "integer", "maximum": 65535 } } }"#)
        .with_uri("https://example.com/schemas/common.json"),
);
```

Relative references resolve against the URI of the schema they appear in, so give the root a URI
when using them, and use hierarchical URIs (`https://…`). Editors on one page can use the same
schema URI as long as its text is the same. See [`yaml-basic`](https://github.com/ctron/monaco-wasm/tree/main/examples/yaml-basic).

The [documentation](https://docs.rs/monaco-wasm) covers ownership and handles, change
notifications, editor options and themes, deployment, and Content Security Policy requirements.

## License

Apache-2.0. The bundled Monaco runtime is MIT licensed; see `js/THIRD_PARTY_NOTICES`.
