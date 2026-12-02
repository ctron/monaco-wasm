use crate::EditorError;
use std::collections::HashSet;

/// One JSON Schema, as JSON text with an optional URI.
///
/// Schemas are parsed when an editor applies them; invalid JSON is rejected
/// with [`EditorError::InvalidOptions`]. Strings convert into a schema
/// without URI.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Schema {
    text: String,
    uri: Option<String>,
}

impl Schema {
    /// A schema from its JSON text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            uri: None,
        }
    }

    /// Sets the URI that identifies the schema and that `$ref`s to it use.
    pub fn with_uri(mut self, uri: impl Into<String>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }
}

impl From<&str> for Schema {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Schema {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// The schemas of one editor: the root schema, which applies to the
/// document, and the schemas it references.
///
/// The bundled JSON language service uses them for validation, completion,
/// and hover. The optional `monaco-yaml` module does the same for YAML.
///
/// # References
///
/// A `$ref` resolves against the schemas added here, never over the
/// network. Add each referenced schema with [`Schemas::add`] (or
/// [`Extend`]) under the URI it is referenced by; they apply to no document
/// by themselves. Relative references resolve against the URI of the
/// referring schema, so give the root a URI when using them. Use
/// hierarchical URIs such as `https://example.com/schemas/common.json`: the
/// JSON service treats `urn:` identifiers in `$ref` as relative paths. The
/// URIs only identify schemas; nothing is downloaded.
///
/// ```rust
/// use monaco_wasm::{Schema, Schemas};
///
/// let mut schemas = Schemas::new(
///     Schema::new(r#"{ "properties": { "port": { "$ref": "common.json#/definitions/port" } } }"#)
///         .with_uri("https://example.com/schemas/server.json"),
/// );
/// schemas.add(
///     Schema::new(r#"{ "definitions": { "port": { "type": "integer", "maximum": 65535 } } }"#)
///         .with_uri("https://example.com/schemas/common.json"),
/// );
/// # assert!(schemas.validate().is_ok());
/// ```
///
/// Editors on one page may use the same URI only with the same text. A
/// `$ref` to a URI that was not added produces a warning in the editor.
///
/// The default is empty: no schema applies. A single schema converts into
/// `Schemas` without references: `Schemas::from(Schema::new(text))` or
/// `Schemas::from(text)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Schemas {
    root: Option<Schema>,
    references: Vec<Schema>,
}

impl Schemas {
    /// Schemas whose root applies to the document. Without a URI, the root
    /// gets a generated one.
    pub fn new(root: impl Into<Schema>) -> Self {
        Self {
            root: Some(root.into()),
            references: Vec::new(),
        }
    }

    /// True when there is neither a root nor a reference.
    pub fn is_empty(&self) -> bool {
        self.root.is_none() && self.references.is_empty()
    }

    /// Adds a schema reachable through `$ref`. It must have a URI.
    pub fn add(&mut self, schema: impl Into<Schema>) -> &mut Self {
        self.references.push(schema.into());
        self
    }

    /// The schema that applies to the document, if any.
    pub fn root(&self) -> Option<&Schema> {
        self.root.as_ref()
    }

    pub fn references(&self) -> &[Schema] {
        &self.references
    }

    /// Checks the URIs as applying the schemas would: every reference needs
    /// a non-blank URI, and URIs must be unique. The JSON text is only
    /// checked when the schemas are applied.
    pub fn validate(&self) -> Result<(), EditorError> {
        self.entries().map(|_| ())
    }

    /// The root first, if any, then the references. A root without URI is
    /// passed as `""`, which the runtime replaces.
    pub(crate) fn entries(&self) -> Result<Vec<(&str, &str)>, EditorError> {
        let mut entries = Vec::with_capacity(1 + self.references.len());
        let mut seen = HashSet::new();
        if let Some(root) = &self.root {
            if let Some(uri) = root.uri() {
                check_uri(uri, &mut seen)?;
            }
            entries.push((root.uri().unwrap_or(""), root.text()));
        }
        for schema in &self.references {
            let uri = schema.uri().ok_or_else(|| {
                EditorError::InvalidOptions("a referenced schema needs a URI".into())
            })?;
            check_uri(uri, &mut seen)?;
            entries.push((uri, schema.text()));
        }
        Ok(entries)
    }
}

impl<S: Into<Schema>> Extend<S> for Schemas {
    fn extend<I: IntoIterator<Item = S>>(&mut self, schemas: I) {
        self.references.extend(schemas.into_iter().map(Into::into));
    }
}

impl From<Schema> for Schemas {
    fn from(root: Schema) -> Self {
        Self::new(root)
    }
}

impl From<&str> for Schemas {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Schemas {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

fn check_uri<'a>(uri: &'a str, seen: &mut HashSet<&'a str>) -> Result<(), EditorError> {
    if uri.trim().is_empty() {
        return Err(EditorError::InvalidOptions(
            "schema URI must not be blank".into(),
        ));
    }
    if !seen.insert(uri) {
        return Err(EditorError::InvalidOptions(format!(
            "schema URI {uri} is used more than once"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_comes_first_then_references_in_order() {
        let mut schemas = Schemas::new("root");
        schemas
            .add(Schema::new("a").with_uri("urn:a"))
            .add(Schema::new("b").with_uri("urn:b"));
        schemas.extend([Schema::new("c").with_uri("urn:c")]);
        assert_eq!(
            schemas.entries().unwrap(),
            [("", "root"), ("urn:a", "a"), ("urn:b", "b"), ("urn:c", "c")]
        );
        assert_eq!(Schemas::from("{}"), Schemas::new(Schema::new("{}")));
    }

    #[test]
    fn default_is_empty_and_may_hold_only_references() {
        assert!(Schemas::default().is_empty());
        assert_eq!(Schemas::default().entries().unwrap(), []);
        let mut references = Schemas::default();
        references.add(Schema::new("{}").with_uri("urn:a"));
        assert!(!references.is_empty());
        assert_eq!(references.root(), None);
        assert_eq!(references.entries().unwrap(), [("urn:a", "{}")]);
    }

    #[test]
    fn rejects_missing_blank_and_duplicate_uris() {
        let mut missing = Schemas::new("{}");
        missing.add("{}");
        assert!(matches!(
            missing.validate(),
            Err(EditorError::InvalidOptions(_))
        ));
        assert!(
            Schemas::new(Schema::new("{}").with_uri(" "))
                .validate()
                .is_err()
        );
        let mut duplicate = Schemas::new(Schema::new("{}").with_uri("urn:x"));
        duplicate.add(Schema::new("{}").with_uri("urn:x"));
        assert!(duplicate.validate().is_err());
        let mut duplicate_reference = Schemas::new("{}");
        duplicate_reference.extend([
            Schema::new("{}").with_uri("urn:y"),
            Schema::new("{}").with_uri("urn:y"),
        ]);
        assert!(duplicate_reference.validate().is_err());
    }
}
