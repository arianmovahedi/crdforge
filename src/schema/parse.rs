//! Parses a Kubernetes CRD OpenAPI v3 schema into the [`Crd`] tree model.

use super::{Crd, Directive, FieldKind};
use serde_yaml::Value as Y;

pub fn parse_crd(key: &'static str, source: &str) -> anyhow::Result<Crd> {
    let doc: Y = serde_yaml::from_str(source)?;
    let group = str_at(&doc["spec"]["group"]).unwrap_or_default();
    // A CRD can list several versions in any order; the one marked
    // `storage: true` is the version the API server keeps, so that is the
    // one the manifest should be written against.
    let versions = doc["spec"]["versions"]
        .as_sequence()
        .ok_or_else(|| anyhow::anyhow!("CRD has no versions"))?;
    let version_node = versions
        .iter()
        .find(|v| v["storage"].as_bool() == Some(true))
        .unwrap_or(&versions[0]);
    let version = str_at(&version_node["name"]).unwrap_or_default();
    let kind = str_at(&doc["spec"]["names"]["kind"]).unwrap_or_default();
    let root_schema = &version_node["schema"]["openAPIV3Schema"];
    let description = str_at(&root_schema["description"])
        .unwrap_or_default()
        .to_string();

    let mut children = vec![metadata_directive()];
    let spec_node = &root_schema["properties"]["spec"];
    if !spec_node.is_null() {
        children.push(directive_from_node(
            "spec",
            spec_node,
            is_required(root_schema, "spec"),
        ));
    }
    // Native Kubernetes kinds (ConfigMap, Role, RoleBinding, …) keep their
    // content fields at the root rather than under `spec`; model them as
    // root directives so they show in the tree, round-trip on import and
    // validate like any other field. apiVersion/kind are regenerated at emit
    // time and status belongs to the server.
    if let Some(props) = root_schema["properties"].as_mapping() {
        for (name, node) in props {
            let name = name.as_str().unwrap_or_default();
            if matches!(name, "apiVersion" | "kind" | "metadata" | "spec" | "status") {
                continue;
            }
            children.push(directive_from_node(
                name,
                node,
                is_required(root_schema, name),
            ));
        }
    }

    let api_version = if group.is_empty() {
        version.to_string() // core group: "v1"
    } else {
        format!("{group}/{version}")
    };
    Ok(Crd {
        key,
        kind: kind.to_string(),
        api_version,
        description: description.clone(),
        root: Directive {
            name: String::new(),
            description,
            kind: FieldKind::Object { children },
            default: None,
            required: true,
        },
    })
}

fn str_at(v: &Y) -> Option<&str> {
    v.as_str()
}

fn is_required(node: &Y, key: &str) -> bool {
    node["required"]
        .as_sequence()
        .map(|s| s.iter().any(|x| x.as_str() == Some(key)))
        .unwrap_or(false)
}

fn directive_from_node(name: &str, node: &Y, required: bool) -> Directive {
    Directive {
        name: name.to_string(),
        description: str_at(&node["description"]).unwrap_or_default().to_string(),
        kind: kind_of(node),
        default: default_str(node),
        required,
    }
}

fn default_str(node: &Y) -> Option<String> {
    let d = &node["default"];
    if d.is_null() {
        return None;
    }
    match d {
        Y::String(s) => Some(s.clone()),
        Y::Number(n) => Some(n.to_string()),
        Y::Bool(b) => Some(b.to_string()),
        _ => None, // complex defaults are shown but not prefilled
    }
}

fn kind_of(node: &Y) -> FieldKind {
    if node
        .get("x-kubernetes-int-or-string")
        .and_then(Y::as_bool)
        .unwrap_or(false)
    {
        return FieldKind::Quantity;
    }

    if let Some(vals) = node.get("enum").and_then(Y::as_sequence) {
        let values: Vec<String> = vals
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        if !values.is_empty() {
            return FieldKind::Enum { values };
        }
    }

    match node.get("type").and_then(Y::as_str) {
        Some("object") => {
            let props = node.get("properties").and_then(Y::as_mapping);
            match props {
                Some(m) if !m.is_empty() => {
                    let children: Vec<Directive> = m
                        .iter()
                        .map(|(k, v)| {
                            let name = k.as_str().unwrap_or_default();
                            directive_from_node(name, v, is_required(node, name))
                        })
                        .collect();
                    FieldKind::Object { children }
                }
                _ => match node.get("additionalProperties") {
                    Some(ap) if ap.is_mapping() => FieldKind::Map {
                        value: Box::new(kind_of(ap)),
                    },
                    _ => FieldKind::FreeForm,
                },
            }
        }
        Some("array") => {
            let items = &node["items"];
            let item_description = str_at(&items["description"])
                .unwrap_or_default()
                .to_string();
            FieldKind::Array {
                item: Box::new(kind_of(items)),
                item_description,
            }
        }
        Some("string") => FieldKind::Str {
            pattern: str_at(&node["pattern"]).map(str::to_string),
        },
        Some("integer") => FieldKind::Integer,
        Some("number") => FieldKind::Number,
        Some("boolean") => FieldKind::Boolean,
        _ => FieldKind::FreeForm,
    }
}

/// The CRD schemas type `metadata` as a bare object; we hand-model the fields
/// the TUI needs so they get the same question flow as spec directives.
fn metadata_directive() -> Directive {
    Directive {
        name: "metadata".into(),
        description: "Standard Kubernetes object metadata.".into(),
        kind: FieldKind::Object {
            children: vec![
                Directive {
                    name: "name".into(),
                    description: "Name of the resource. Must be a lowercase alphanumeric \
                                   label ('a-z', '0-9', '-'), starting and ending with an \
                                   alphanumeric character."
                        .into(),
                    kind: FieldKind::Str {
                        pattern: Some(r"^[a-z0-9]([-a-z0-9]*[a-z0-9])?$".into()),
                    },
                    default: None,
                    required: true,
                },
                Directive {
                    name: "namespace".into(),
                    description: "Namespace the resource lives in. When omitted, the \
                                 manifest is applied in the current namespace."
                        .into(),
                    kind: FieldKind::Str { pattern: None },
                    default: None,
                    required: false,
                },
                Directive {
                    name: "labels".into(),
                    description: "Key/value labels attached to the resource.".into(),
                    kind: FieldKind::Map {
                        value: Box::new(FieldKind::Str { pattern: None }),
                    },
                    default: None,
                    required: false,
                },
                Directive {
                    name: "annotations".into(),
                    description: "Key/value annotations attached to the resource.".into(),
                    kind: FieldKind::Map {
                        value: Box::new(FieldKind::Str { pattern: None }),
                    },
                    default: None,
                    required: false,
                },
            ],
        },
        default: None,
        required: true,
    }
}
