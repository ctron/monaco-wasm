//! monaco-dioxus quickstart: a small JSON playground.
//!
//! The editor owns its text. The app keeps an `EditorHandle` and reads or
//! replaces the document only when the user asks (Format, Download, Load
//! sample). Change notifications carry a version, not the text, so typing
//! never copies the document into signals.

use dioxus::prelude::*;
use js_sys::Array;
use monaco_dioxus::{
    ContentChange, EditorError, EditorHandle, EditorOptions, LineNumbers, MonacoEditor, WordWrap,
    set_theme,
};
use monaco_yaml::Yaml;
use serde_json::{Value, from_str, to_string_pretty};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url, console, window};

/// The crates' version as a `major.minor` dependency requirement: the
/// quickstarts share the workspace version with the crates.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);

const SAMPLE: &str = r#"{
  "name": "monaco-dioxus",
  "description": "Monaco in Dioxus, from Cargo dependencies only",
  "features": ["json diagnostics", "themes", "no npm", "no CDN"],
  "editor": {
    "fontSize": 14,
    "wordWrap": false
  },
  "tip": "Press Ctrl+Space inside \"editor\" for schema completion, or delete a comma to see diagnostics."
}
"#;

/// Describes the sample, for completion (Ctrl+Space), hover, and validation.
/// It also applies after switching the language to YAML.
const SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "name": { "type": "string", "description": "Project name" },
    "description": { "type": "string", "description": "One-line summary" },
    "features": {
      "type": "array",
      "description": "What the editor brings",
      "items": { "type": "string" },
      "uniqueItems": true
    },
    "editor": {
      "type": "object",
      "description": "Editor settings",
      "properties": {
        "fontSize": { "type": "number", "minimum": 8, "maximum": 40 },
        "wordWrap": { "type": "boolean" },
        "theme": { "enum": ["vs", "vs-dark", "hc-light", "hc-black"] }
      },
      "additionalProperties": false
    },
    "tip": { "type": "string" }
  },
  "required": ["name"],
  "additionalProperties": false
}"#;

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
}

impl Theme {
    const ALL: [Theme; 4] = [
        Theme::Light,
        Theme::Dark,
        Theme::HighContrastLight,
        Theme::HighContrastDark,
    ];

    /// Monaco's built-in theme name.
    fn monaco_name(self) -> &'static str {
        match self {
            Theme::Light => "vs",
            Theme::Dark => "vs-dark",
            Theme::HighContrastLight => "hc-light",
            Theme::HighContrastDark => "hc-black",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Theme::Light => "Light",
            Theme::Dark => "Dark",
            Theme::HighContrastLight => "High contrast light",
            Theme::HighContrastDark => "High contrast dark",
        }
    }

    fn is_dark(self) -> bool {
        matches!(self, Theme::Dark | Theme::HighContrastDark)
    }

    fn preferred() -> Theme {
        let prefers_dark = window()
            .and_then(|window| {
                window
                    .match_media("(prefers-color-scheme: dark)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|query| query.matches());
        if prefers_dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
}

/// What the status bar shows, updated from change notifications.
#[derive(Clone, Default, PartialEq)]
struct Status {
    edits: u32,
    version: Option<f64>,
    last_was_replacement: bool,
}

/// Pretty-prints JSON, keeping key order.
fn format_json(text: &str) -> Result<String, String> {
    let value: Value = from_str(text).map_err(|error| format!("Not valid JSON: {error}"))?;
    let mut formatted = to_string_pretty(&value).map_err(|error| error.to_string())?;
    formatted.push('\n');
    Ok(formatted)
}

/// Offers `text` as a file download.
fn download(text: &str, file_name: &str) -> Result<(), JsValue> {
    let document = window()
        .and_then(|window| window.document())
        .ok_or("no document")?;
    let options = BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = Blob::new_with_str_sequence_and_options(&Array::of1(&text.into()), &options)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = document.create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download(file_name);
    link.click();
    Url::revoke_object_url(&url)
}

/// Statements setting the options that differ from the defaults, and the
/// crate items they name.
fn changed_options(options: &EditorOptions) -> (Vec<String>, Vec<&'static str>) {
    let defaults = EditorOptions::default();
    let mut lines = Vec::new();
    let mut names = Vec::new();
    if options.read_only != defaults.read_only {
        lines.push(format!("options.read_only = {};", options.read_only));
    }
    if options.font_size != defaults.font_size {
        lines.push(format!("options.font_size = {:?};", options.font_size));
    }
    if options.word_wrap != defaults.word_wrap {
        lines.push(format!(
            "options.word_wrap = WordWrap::{:?};",
            options.word_wrap
        ));
        names.push("WordWrap");
    }
    if options.minimap_enabled != defaults.minimap_enabled {
        lines.push(format!(
            "options.minimap_enabled = {};",
            options.minimap_enabled
        ));
    }
    if options.line_numbers != defaults.line_numbers {
        lines.push(format!(
            "options.line_numbers = LineNumbers::{:?};",
            options.line_numbers
        ));
        names.push("LineNumbers");
    }
    if options.aria_label != defaults.aria_label {
        lines.push(format!(
            "options.aria_label = {:?}.into();",
            options.aria_label
        ));
    }
    if !lines.is_empty() {
        names.push("EditorOptions");
    }
    (lines, names)
}

/// A `use` line for `names` from `krate`, sorted as rustfmt sorts them.
fn use_line(krate: &str, mut names: Vec<&str>) -> String {
    names.sort_unstable();
    match names.as_slice() {
        [name] => format!("use {krate}::{name};\n"),
        _ => format!("use {krate}::{{{}}};\n", names.join(", ")),
    }
}

/// The "Use it in your app" snippet, following the current settings.
fn usage(theme: Theme, language: &str, options: &EditorOptions) -> String {
    let yaml = language == "yaml";
    let (option_lines, mut names) = changed_options(options);
    names.push("MonacoEditor");
    let mut body = String::new();
    if theme != Theme::Light {
        names.push("set_theme");
        body += &format!(
            "    use_effect(|| {{\n        let _ = set_theme({:?});\n    }});\n",
            theme.monaco_name()
        );
    }
    if !option_lines.is_empty() {
        body += "    let mut options = EditorOptions::default();\n";
        for line in &option_lines {
            body += &format!("    {line}\n");
        }
    }
    let mut attrs = vec![format!("language: {language:?}")];
    if language == "json" {
        attrs.push(r#"initial_value: "{{}}""#.into());
    }
    if yaml {
        attrs.push("modules: [Yaml]".into());
    }
    if !option_lines.is_empty() {
        attrs.push("options".into());
    }
    let one_line = format!("    rsx! {{ MonacoEditor {{ {} }} }}", attrs.join(", "));
    let element = if one_line.len() <= 80 {
        one_line
    } else {
        let attrs: String = attrs
            .iter()
            .map(|a| format!("            {a},\n"))
            .collect();
        format!("    rsx! {{\n        MonacoEditor {{\n{attrs}        }}\n    }}")
    };
    let (dependency, use_yaml) = if yaml {
        (
            format!("\nmonaco-yaml = \"{VERSION}\""),
            "use monaco_yaml::Yaml;\n",
        )
    } else {
        (String::new(), "")
    };
    let use_dioxus = use_line("monaco_dioxus", names);
    format!(
        r#"[dependencies]
dioxus = {{ version = "0.7", features = ["web"] }}
monaco-dioxus = {{ version = "{VERSION}", features = ["web"] }}{dependency}

use dioxus::prelude::*;
{use_dioxus}{use_yaml}
#[component]
fn App() -> Element {{
{body}{element}
}}"#
    )
}

#[component]
fn App() -> Element {
    let mut handle = use_signal(|| None::<EditorHandle>);
    let mut theme = use_signal(Theme::preferred);
    let mut language = use_signal(|| "json".to_owned());
    let mut options = use_signal(EditorOptions::default);
    let mut status = use_signal(Status::default);
    let mut message = use_signal(|| None::<String>);

    // The theme is global to Monaco; apply it whenever it changes.
    use_effect(move || {
        if let Err(error) = set_theme(theme().monaco_name()) {
            console::error_1(&error.to_string().into());
        }
    });

    // Runs `action` against the mounted editor and shows its outcome.
    let mut with_editor = move |action: fn(&EditorHandle) -> Result<Option<String>, String>| {
        let Some(outcome) = handle.read().as_ref().map(action) else {
            return;
        };
        match outcome {
            Ok(note) => message.set(note),
            Err(error) => message.set(Some(error)),
        }
    };

    let snippet = usage(theme(), &language.read(), &options.read());
    let last_change = match status().version {
        None => "No changes yet".to_string(),
        Some(version) => format!(
            "{} edits · version {} · last change: {}",
            status().edits,
            version,
            if status().last_was_replacement {
                "document replaced"
            } else {
                "typing"
            }
        ),
    };

    rsx! {
        div { class: if theme().is_dark() { "app dark" } else { "app" },
            header {
                h1 { "monaco-dioxus" }
                p {
                    "The Monaco editor in a Dioxus app — built from Cargo dependencies only. No npm, no CDN. "
                    a { href: "https://docs.rs/monaco-dioxus", "Documentation" }
                }
            }

            nav { class: "toolbar", aria_label: "Editor settings",
                label {
                    "Theme "
                    select {
                        onchange: move |event| {
                            let name = event.value();
                            if let Some(selected) = Theme::ALL.into_iter().find(|t| t.monaco_name() == name) {
                                theme.set(selected);
                            }
                        },
                        for option in Theme::ALL {
                            option {
                                value: option.monaco_name(),
                                selected: theme() == option,
                                "{option.label()}"
                            }
                        }
                    }
                }
                label {
                    "Language "
                    select {
                        onchange: move |event| language.set(event.value()),
                        option { value: "json", selected: language() == "json", "JSON" }
                        option { value: "yaml", selected: language() == "yaml", "YAML" }
                        option { value: "plaintext", selected: language() == "plaintext", "Plain text" }
                    }
                }
                label {
                    "Font size "
                    input {
                        r#type: "number",
                        min: "8",
                        max: "40",
                        value: "{options.read().font_size}",
                        onchange: move |event| {
                            if let Ok(size) = event.value().parse() {
                                options.write().font_size = size;
                            }
                        },
                    }
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.read().word_wrap == WordWrap::On,
                        onchange: move |event| {
                            options.write().word_wrap = if event.checked() { WordWrap::On } else { WordWrap::Off };
                        },
                    }
                    " Word wrap"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.read().line_numbers == LineNumbers::On,
                        onchange: move |event| {
                            options.write().line_numbers = if event.checked() { LineNumbers::On } else { LineNumbers::Off };
                        },
                    }
                    " Line numbers"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.read().minimap_enabled,
                        onchange: move |event| options.write().minimap_enabled = event.checked(),
                    }
                    " Minimap"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.read().read_only,
                        onchange: move |event| options.write().read_only = event.checked(),
                    }
                    " Read-only"
                }
                span { class: "actions",
                    button {
                        onclick: move |_| {
                            with_editor(|editor| {
                                let text = editor.value().map_err(|error| error.to_string())?;
                                let formatted = format_json(&text)?;
                                editor.replace_document(&formatted).map_err(|error| error.to_string())?;
                                Ok(Some("Formatted.".into()))
                            })
                        },
                        "Format"
                    }
                    button {
                        onclick: move |_| {
                            with_editor(|editor| {
                                editor.replace_document(SAMPLE).map_err(|error| error.to_string())?;
                                Ok(None)
                            })
                        },
                        "Load sample"
                    }
                    button {
                        onclick: move |_| {
                            with_editor(|editor| {
                                let text = editor.value().map_err(|error| error.to_string())?;
                                download(&text, "document.json")
                                    .map_err(|error| format!("Download failed: {error:?}"))?;
                                Ok(Some(format!("Downloaded {} characters.", text.chars().count())))
                            })
                        },
                        "Download"
                    }
                }
            }

            main {
                // The component defaults to 20rem high; here it fills the page.
                MonacoEditor {
                    modules: Yaml,
                    class: "editor",
                    style: "height: 100%",
                    language: language(),
                    initial_value: SAMPLE,
                    schemas: SCHEMA,
                    options: options(),
                    on_ready: move |ready| handle.set(Some(ready)),
                    on_change: move |change: ContentChange| {
                        let mut status = status.write();
                        status.edits += 1;
                        status.version = Some(change.version_id);
                        status.last_was_replacement = change.is_flush;
                    },
                    on_error: move |error: EditorError| message.set(Some(error.to_string())),
                }
            }

            footer {
                span { "{last_change}" }
                if let Some(text) = message() {
                    span { class: "message", role: "status", "{text}" }
                }
            }

            details { class: "usage",
                summary { "Use it in your app" }
                pre { code { "{snippet}" } }
            }
        }
    }
}

fn main() {
    dioxus::launch(App);
}
