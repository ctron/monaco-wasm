# monaco-wasm

[![CI](https://img.shields.io/github/actions/workflow/status/ctron/monaco-wasm/ci.yml?branch=main&label=CI)](https://github.com/ctron/monaco-wasm/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/monaco-wasm.svg)](https://crates.io/crates/monaco-wasm)
[![docs.rs](https://img.shields.io/docsrs/monaco-wasm)](https://docs.rs/monaco-wasm)

The [Monaco editor](https://microsoft.github.io/monaco-editor/) for Rust web applications, with
components for [Yew](https://yew.rs), [Leptos](https://leptos.dev), and [Dioxus](https://dioxuslabs.com). The editor runtime, its
stylesheet, and the editor and JSON workers are bundled in the crate: add a Cargo dependency, with
no npm install, CDN, or worker configuration.

| Crate | Use it for | Documentation |
| --- | --- | --- |
| [`monaco-yew`](crates/monaco-yew) | A `MonacoEditor` component for Yew 0.23 | [docs.rs](https://docs.rs/monaco-yew) |
| [`monaco-leptos`](crates/monaco-leptos) | A `MonacoEditor` component for Leptos 0.8 (CSR, SSR, hydration) | [docs.rs](https://docs.rs/monaco-leptos) |
| [`monaco-dioxus`](crates/monaco-dioxus) | A `MonacoEditor` component for Dioxus 0.7 (web, fullstack) | [docs.rs](https://docs.rs/monaco-dioxus) |
| [`monaco-wasm`](crates/monaco-wasm) | The framework-free core: plain Rust/WASM, or your own integration | [docs.rs](https://docs.rs/monaco-wasm) |
| [`monaco-yaml`](crates/monaco-yaml) | Optional YAML support (validation, completion, hover, formatting) for any of the above | [docs.rs](https://docs.rs/monaco-yaml) |

Each crate's README shows how to add it, with a minimal example and a link to a complete example
project. The documentation on docs.rs covers the properties, reading and replacing the text,
editor options, JSON Schemas, server-side rendering, and deployment (including Content Security
Policy requirements). The examples that need no server run [live on GitHub Pages](https://ctron.github.io/monaco-wasm/).

## Compatibility

| Component | Support |
| --- | --- |
| Rust | 1.88 or newer |
| Monaco | 0.57.0 (bundled) |
| Languages | JSON (with validation and JSON Schema), plain text; YAML (with JSON Schema) through `monaco-yaml` |
| Yew | 0.23 |
| Leptos | 0.8 |
| Dioxus | 0.7 (web, fullstack) |
| Browsers | Tested with Chromium |

> [!TIP]
> Use wasm-bindgen 0.2.130 or newer. Older versions take about a minute to compile `monaco-wasm`
> after every clean or update, because of the size of the bundled editor runtime. With 0.2.130 it
> takes under a second. To update an existing lock file, run
> `cargo update -p wasm-bindgen -p web-sys -p js-sys`, since `web-sys` and `js-sys` pin the
> wasm-bindgen version.

## Development

Building, testing, and the maintainer tooling are described in [DEVELOPMENT.md](DEVELOPMENT.md).

## License

Apache-2.0, see [LICENSE](LICENSE). The bundled Monaco runtime is MIT licensed; see
[`crates/monaco-wasm/js/THIRD_PARTY_NOTICES`](crates/monaco-wasm/js/THIRD_PARTY_NOTICES).
