//! Low-level bindings to the bundled Monaco runtime.
//!
//! `generated` is produced by ts-gen from a facade checked against Monaco's
//! declarations (`tools/bindings`); `manual` binds the bundled bridge. Use the
//! `try_*` methods: the others do not catch JavaScript exceptions.
//!
//! Raw objects are mutable capabilities: callers must not dispose, replace
//! the model of, or keep using a raw editor obtained from an
//! [`EditorHandle`](crate::EditorHandle) after its owner is disposed. Objects
//! created directly through [`EditorApi`] are owned by the caller, who must
//! dispose them.

#[allow(clippy::all)]
mod generated;
mod manual;

pub use generated::*;
pub use manual::{ChangeRelay, active_relay_count, registered_schema_count};
pub(crate) use manual::{
    clear_model_schema, create_editor_model, mark_module_registered, module_monaco,
    module_registered, queue_microtask, register_module_worker, schema_registry, set_model_schema,
    unregister_module_worker,
};
use wasm_bindgen::JsValue;

/// Returns the `monaco.editor` API, initializing the bundled runtime on
/// first use. No ownership is attached to the returned object.
pub fn editor_api() -> Result<EditorApi, JsValue> {
    manual::get_editor_api()
}
