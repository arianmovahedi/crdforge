//! Imports an existing custom-resource manifest so it can be edited in the
//! TUI: detects the resource kind by its apiVersion/kind, loads the matching
//! bundled schema, and keeps the `metadata` and `spec` sections.

use crate::schema::BUNDLED;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value as J};
use std::path::Path;

#[derive(Debug)]
pub struct Imported {
    /// registry key of the matched CRD
    pub crd_key: &'static str,
    /// metadata + spec of the manifest
    pub values: J,
}

pub fn import_file(path: &Path) -> Result<Imported> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    let imported = import_str(&text)
        .with_context(|| format!("parsing {}", path.display()))?;
    Ok(imported)
}

pub fn import_str(text: &str) -> Result<Imported> {
    let doc: J = serde_yaml::from_str(text).context("the file is not valid YAML")?;
    let obj = doc
        .as_object()
        .context("the manifest is not a YAML mapping")?;

    let api_version = obj.get("apiVersion").and_then(J::as_str).unwrap_or("");
    let kind = obj.get("kind").and_then(J::as_str).unwrap_or("");
    if api_version.is_empty() || kind.is_empty() {
        bail!("the manifest has no apiVersion/kind; cannot tell which resource it is");
    }

    let Some(entry) = BUNDLED
        .iter()
        .find(|b| b.api_version == api_version && b.label == kind)
    else {
        let supported: Vec<String> = BUNDLED
            .iter()
            .map(|b| format!("{} ({})", b.label, b.api_version))
            .collect();
        bail!(
            "unsupported resource {kind} ({api_version}).\nSupported kinds:\n  {}",
            supported.join("\n  ")
        );
    };

    // Keep only what the editor manages: metadata, spec, and any other
    // root-level content (ConfigMap.data, Role.rules, …). apiVersion/kind are
    // regenerated at emit time and status belongs to the server.
    let mut values = json!({});
    let v = values.as_object_mut().unwrap();
    for (key, val) in obj {
        if matches!(key.as_str(), "apiVersion" | "kind" | "status") {
            continue;
        }
        v.insert(key.clone(), val.clone());
    }

    Ok(Imported {
        crd_key: entry.key,
        values,
    })
}
