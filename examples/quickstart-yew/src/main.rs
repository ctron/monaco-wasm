//! monaco-yew quickstart: a small JSON playground.
//!
//! The editor owns its text. The app keeps an `EditorHandle` and reads or
//! replaces the document only when the user asks (Format, Download, Load
//! sample). Change notifications carry a version, not the text, so typing
//! never copies the document into Yew state.

use js_sys::Array;
use monaco_yaml::Yaml;
use monaco_yew::Modules;
use monaco_yew::{
    ContentChange, EditorError, EditorHandle, EditorOptions, LineNumbers, MonacoEditor, Schemas,
    WordWrap, set_theme,
};
use serde_json::{Value, from_str, to_string_pretty};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Blob, BlobPropertyBag, HtmlAnchorElement, HtmlInputElement, HtmlSelectElement, Url, console,
    window,
};
use yew::Renderer;
use yew::prelude::*;

/// The crates' version as a `major.minor` dependency requirement: the
/// quickstarts share the workspace version with the crates.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);

const SAMPLE: &str = r#"{
  "name": "monaco-yew",
  "description": "Monaco in Yew, from Cargo dependencies only",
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
            "    use_effect_with((), |_| {{\n        let _ = set_theme({:?});\n    }});\n",
            theme.monaco_name()
        );
    }
    if !option_lines.is_empty() {
        body += "    let mut options = EditorOptions::default();\n";
        for line in &option_lines {
            body += &format!("    {line}\n");
        }
    }
    let mut attrs = vec![format!("language={language:?}")];
    if language == "json" {
        attrs.push(r#"initial_value="{}""#.into());
    }
    if yaml {
        names.push("Modules");
        attrs.push("modules={Modules::from([Yaml])}".into());
    }
    if !option_lines.is_empty() {
        attrs.push("{options}".into());
    }
    let one_line = format!("    html! {{ <MonacoEditor {} /> }}", attrs.join(" "));
    let element = if one_line.len() <= 80 {
        one_line
    } else {
        let attrs: String = attrs.iter().map(|a| format!("            {a}\n")).collect();
        format!("    html! {{\n        <MonacoEditor\n{attrs}        />\n    }}")
    };
    let (dependency, use_yaml) = if yaml {
        (
            format!("\nmonaco-yaml = \"{VERSION}\""),
            "use monaco_yaml::Yaml;\n",
        )
    } else {
        (String::new(), "")
    };
    let use_yew = use_line("monaco_yew", names);
    format!(
        r#"[dependencies]
yew = {{ version = "0.23", features = ["csr"] }}
monaco-yew = "{VERSION}"{dependency}

{use_yaml}{use_yew}use yew::prelude::*;

#[function_component(App)]
fn app() -> Html {{
{body}{element}
}}"#
    )
}

#[function_component(App)]
fn app() -> Html {
    let handle = use_mut_ref(|| None::<EditorHandle>);
    let theme = use_state(Theme::preferred);
    let language = use_state(|| AttrValue::from("json"));
    let options = use_state(EditorOptions::default);
    let status = use_state(Status::default);
    let message = use_state(|| None::<String>);

    // The theme is global to Monaco; apply it whenever it changes.
    use_effect_with(*theme, |theme| {
        if let Err(error) = set_theme(theme.monaco_name()) {
            console::error_1(&error.to_string().into());
        }
    });

    let on_ready = {
        let handle = handle.clone();
        Callback::from(move |ready| *handle.borrow_mut() = Some(ready))
    };
    let on_change = {
        let status = status.clone();
        Callback::from(move |change: ContentChange| {
            status.set(Status {
                edits: status.edits + 1,
                version: Some(change.version_id),
                last_was_replacement: change.is_flush,
            });
        })
    };
    let on_error = {
        let message = message.clone();
        Callback::from(move |error: EditorError| message.set(Some(error.to_string())))
    };

    // Runs `action` against the mounted editor and shows its outcome.
    let with_editor = |action: fn(&EditorHandle) -> Result<Option<String>, String>| {
        let (handle, message) = (handle.clone(), message.clone());
        Callback::from(move |_: MouseEvent| {
            let Some(editor) = handle.borrow().clone() else {
                return;
            };
            match action(&editor) {
                Ok(note) => message.set(note),
                Err(error) => message.set(Some(error)),
            }
        })
    };
    let format = with_editor(|editor| {
        let text = editor.value().map_err(|error| error.to_string())?;
        let formatted = format_json(&text)?;
        editor
            .replace_document(&formatted)
            .map_err(|error| error.to_string())?;
        Ok(Some("Formatted.".into()))
    });
    let load_sample = with_editor(|editor| {
        editor
            .replace_document(SAMPLE)
            .map_err(|error| error.to_string())?;
        Ok(None)
    });
    let save = with_editor(|editor| {
        let text = editor.value().map_err(|error| error.to_string())?;
        download(&text, "document.json").map_err(|error| format!("Download failed: {error:?}"))?;
        Ok(Some(format!(
            "Downloaded {} characters.",
            text.chars().count()
        )))
    });

    let on_theme = {
        let theme = theme.clone();
        Callback::from(move |event: Event| {
            let index: usize = event
                .target_unchecked_into::<HtmlSelectElement>()
                .selected_index()
                .max(0) as usize;
            theme.set(Theme::ALL[index]);
        })
    };
    let on_language = {
        let language = language.clone();
        Callback::from(move |event: Event| {
            language.set(
                event
                    .target_unchecked_into::<HtmlSelectElement>()
                    .value()
                    .into(),
            );
        })
    };
    // Each toggle copies the options, changes one field, and sets them; the
    // component applies the difference to the existing editor.
    let toggle = |apply: fn(&mut EditorOptions, bool)| {
        let options = options.clone();
        Callback::from(move |event: Event| {
            let checked = event.target_unchecked_into::<HtmlInputElement>().checked();
            let mut next = (*options).clone();
            apply(&mut next, checked);
            options.set(next);
        })
    };
    let on_font_size = {
        let options = options.clone();
        Callback::from(move |event: Event| {
            if let Ok(size) = event
                .target_unchecked_into::<HtmlInputElement>()
                .value()
                .parse()
            {
                let mut next = (*options).clone();
                next.font_size = size;
                options.set(next);
            }
        })
    };

    let snippet = usage(*theme, &language, &options);
    let page_class = classes!("app", theme.is_dark().then_some("dark"));
    let last_change = match status.version {
        None => "No changes yet".to_string(),
        Some(version) => format!(
            "{} edits · version {} · last change: {}",
            status.edits,
            version,
            if status.last_was_replacement {
                "document replaced"
            } else {
                "typing"
            }
        ),
    };

    html! {
        <div class={page_class}>
            <header>
                <h1>{"monaco-yew"}</h1>
                <p>
                    {"The Monaco editor in a Yew app — built from Cargo dependencies only. No npm, no CDN. "}
                    <a href="https://docs.rs/monaco-yew">{"Documentation"}</a>
                </p>
            </header>

            <nav class="toolbar" aria-label="Editor settings">
                <label>
                    {"Theme "}
                    <select onchange={on_theme}>
                        { for Theme::ALL.iter().map(|option| html! {
                            <option selected={*option == *theme}>{option.label()}</option>
                        }) }
                    </select>
                </label>
                <label>
                    {"Language "}
                    <select onchange={on_language}>
                        <option value="json" selected={*language == "json"}>{"JSON"}</option>
                        <option value="yaml" selected={*language == "yaml"}>{"YAML"}</option>
                        <option value="plaintext" selected={*language == "plaintext"}>{"Plain text"}</option>
                    </select>
                </label>
                <label>
                    {"Font size "}
                    <input type="number" min="8" max="40" value={options.font_size.to_string()} onchange={on_font_size} />
                </label>
                <label>
                    <input type="checkbox" checked={options.word_wrap == WordWrap::On}
                        onchange={toggle(|o, on| o.word_wrap = if on { WordWrap::On } else { WordWrap::Off })} />
                    {" Word wrap"}
                </label>
                <label>
                    <input type="checkbox" checked={options.line_numbers == LineNumbers::On}
                        onchange={toggle(|o, on| o.line_numbers = if on { LineNumbers::On } else { LineNumbers::Off })} />
                    {" Line numbers"}
                </label>
                <label>
                    <input type="checkbox" checked={options.minimap_enabled}
                        onchange={toggle(|o, on| o.minimap_enabled = on)} />
                    {" Minimap"}
                </label>
                <label>
                    <input type="checkbox" checked={options.read_only}
                        onchange={toggle(|o, on| o.read_only = on)} />
                    {" Read-only"}
                </label>
                <span class="actions">
                    <button onclick={format}>{"Format"}</button>
                    <button onclick={load_sample}>{"Load sample"}</button>
                    <button onclick={save}>{"Download"}</button>
                </span>
            </nav>

            <main>
                // The component defaults to 20rem high; here it fills the page.
                <MonacoEditor
                    modules={Modules::from([Yaml])}
                    class="editor"
                    style="height: 100%"
                    language={(*language).clone()}
                    initial_value={SAMPLE}
                    schemas={Schemas::from(SCHEMA)}
                    options={(*options).clone()}
                    {on_ready}
                    {on_change}
                    {on_error}
                />
            </main>

            <footer>
                <span>{last_change}</span>
                if let Some(text) = &*message {
                    <span class="message" role="status">{text}</span>
                }
            </footer>

            <details class="usage">
                <summary>{"Use it in your app"}</summary>
                <pre><code>{snippet}</code></pre>
            </details>
        </div>
    }
}

fn main() {
    Renderer::<App>::new().render();
}
