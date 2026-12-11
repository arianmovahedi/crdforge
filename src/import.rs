//! Imports an existing custom-resource manifest so it can be edited in the
//! TUI: detects the resource kind of every document by its apiVersion/kind,
//! loads the matching bundled schema, and keeps the `metadata` and `spec`
//! sections. Multi-document files (`---`-separated) import whole: each
//! document becomes one open document in the editor, and a file whose
//! document cannot be matched is refused outright rather than silently
//! dropping content on write-back.

use crate::schema::BUNDLED;
use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value as J};
use serde_yaml::Deserializer;
use std::path::Path;

#[derive(Debug)]
pub struct Imported {
    /// registry key of the matched CRD
    pub crd_key: &'static str,
    /// metadata + spec of the manifest
    pub values: J,
}

/// Every document of a manifest file, in file order: one `Imported` per
/// `---`-separated document (a single-doc file returns a one-element
/// vector). Empty segments between markers are skipped.
pub fn import_file(path: &Path) -> Result<Vec<Imported>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    import_str(&text).with_context(|| format!("parsing {}", path.display()))
}

pub fn import_str(text: &str) -> Result<Vec<Imported>> {
    let mut docs = Vec::new();
    for (n, doc) in Deserializer::from_str(text).into_iter().enumerate() {
        let doc: J = J::deserialize(doc).map_err(|e| {
            // errors for any document past the first say which one
            if n == 0 {
                anyhow!("the file is not valid YAML: {e}")
            } else {
                anyhow!("document {} of the file is not valid YAML: {e}", n + 1)
            }
        })?;
        if doc.is_null() {
            // an empty segment: leading/trailing `---` markers
            continue;
        }
        let Some(obj) = doc.as_object() else {
            if n == 0 {
                bail!("the manifest is not a YAML mapping");
            }
            bail!("document {} of the file is not a YAML mapping", n + 1);
        };

        let api_version = obj.get("apiVersion").and_then(J::as_str).unwrap_or("");
        let kind = obj.get("kind").and_then(J::as_str).unwrap_or("");
        if api_version.is_empty() || kind.is_empty() {
            if n == 0 {
                bail!("the manifest has no apiVersion/kind; cannot tell which resource it is");
            }
            bail!(
                "document {} of the file has no apiVersion/kind; cannot tell which resource it is",
                n + 1
            );
        }

        let Some(entry) = BUNDLED
            .iter()
            .find(|b| b.api_version == api_version && b.label == kind)
        else {
            let supported: Vec<String> = BUNDLED
                .iter()
                .map(|b| format!("{} ({})", b.label, b.api_version))
                .collect();
            if n == 0 {
                bail!(
                    "unsupported resource {kind} ({api_version}).\nSupported kinds:\n  {}",
                    supported.join("\n  ")
                );
            }
            bail!(
                "document {} of the file is an unsupported resource {kind} ({api_version}).\nSupported kinds:\n  {}",
                n + 1,
                supported.join("\n  ")
            );
        };

        // Keep only what the editor manages: metadata, spec, and any other
        // root-level content (ConfigMap.data, Role.rules, …). apiVersion/kind
        // are regenerated at emit time and status belongs to the server.
        let mut values = json!({});
        let v = values.as_object_mut().unwrap();
        for (key, val) in obj {
            if matches!(key.as_str(), "apiVersion" | "kind" | "status") {
                continue;
            }
            v.insert(key.clone(), val.clone());
        }

        docs.push(Imported {
            crd_key: entry.key,
            values,
        });
    }
    if docs.is_empty() {
        bail!("the file contains no YAML documents");
    }
    Ok(docs)
}
