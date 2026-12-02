# monaco-yaml

Optional YAML highlighting and worker-backed language services for monaco-wasm, released
with it under the same version. Since 0.2, YAML is no longer built into the core runtime:
applications without this crate ship none of its assets. Pass its fieldless `Yaml` module to the
editor, here with [`monaco-yew`](https://crates.io/crates/monaco-yew):

```rust
use monaco_yaml::Yaml;
use monaco_yew::{Modules, MonacoEditor};
use yew::prelude::*;

#[function_component(App)]
fn app() -> Html {
    html! { <MonacoEditor language="yaml" modules={Modules::from([Yaml])} /> }
}
```

Plain WASM applications set the modules on the `EditorConfig`:

```rust
use monaco_wasm::EditorConfig;
use monaco_yaml::Yaml;

let mut config = EditorConfig::default();
config.language = "yaml".into();
config.modules = [Yaml].into();
```

`Modules` accepts a single module (`Yaml.into()`), an array (`[Yaml].into()`),
a vector (`vec![Yaml].into()`), or a borrowed slice (`slice.into()`). Borrowed
slices and arrays clone their elements; owned inputs need no `Clone` bound.
Iterators of modules can also use `.collect::<Modules>()`.

Leptos accepts `modules=Yaml` or `modules=[Yaml]`, Dioxus accepts `modules: Yaml`
or `modules: [Yaml]`, and Yew accepts `modules={Modules::from(Yaml)}` with `Modules` imported from `monaco_yew`.

Framework components accept the same `modules` property. It is read once on mount.
Modules initialize before the editor and model. Successful registration happens
once per page and is visible to all editors. Disposing an editor does not unregister
YAML. Initialization failures use the editor's existing error path.

Includes validation, completion, hover, and formatting. An editor's JSON
Schemas (`EditorConfig::schemas`, `EditorHandle::set_schemas`, or the components'
`schemas` prop), including the schemas the root references, drives YAML completion,
hover, and validation just as it does for JSON. Remote schema requests are
disabled. Runtime and worker assets are bundled; consumers need no npm,
CDN, or worker configuration. Uses the core runtime's documented CSP.

A complete example: [`yaml-basic`](https://github.com/ctron/monaco-wasm/tree/main/examples/yaml-basic).
