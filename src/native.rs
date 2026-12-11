//! Native Kubernetes resources (Pod, Deployment, ConfigMap, …) are not CRDs,
//! so they have no CRD schema file. Their documentation lives in the
//! Kubernetes OpenAPI specification (`swagger.json`), keyed by definitions
//! like `io.k8s.api.core.v1.Pod`. [`extract`] pulls each registered kind out
//! of that spec, inlines every `$ref`, and writes a CRD-shaped YAML file that
//! the bundled-schema parser understands unchanged.

use anyhow::{Context, Result};
use serde_json::{json, Map, Value as J};
use std::path::Path;

/// Where the upstream Kubernetes OpenAPI 2.0 spec is fetched from. Pinned to
/// a release branch for stability.
pub const SWAGGER_URL: &str = "https://raw.githubusercontent.com/kubernetes/kubernetes/release-1.32/api/openapi-spec/swagger.json";

/// One native kind to extract: enough to rebuild the CRD-shaped wrapper.
pub struct NativeKind {
    pub key: &'static str,
    pub kind: &'static str,
    /// e.g. "v1", "apps/v1", "rbac.authorization.k8s.io/v1"
    pub api_version: &'static str,
    /// e.g. "io.k8s.api.core.v1.Pod"
    pub definition: &'static str,
    pub blurb: &'static str,
}

pub const NATIVE: &[NativeKind] = &[
    NativeKind {
        key: "pod",
        kind: "Pod",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.Pod",
        blurb: "Smallest deployable unit: one or more containers sharing storage and network",
    },
    NativeKind {
        key: "namespace",
        kind: "Namespace",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.Namespace",
        blurb: "Virtual cluster boundary scoping names and quotas",
    },
    NativeKind {
        key: "configmap",
        kind: "ConfigMap",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.ConfigMap",
        blurb: "Non-confidential configuration data for pods to consume",
    },
    NativeKind {
        key: "secret",
        kind: "Secret",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.Secret",
        blurb: "Sensitive data (base64) consumed by pods",
    },
    NativeKind {
        key: "serviceaccount",
        kind: "ServiceAccount",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.ServiceAccount",
        blurb: "Identity pods use when talking to the API server",
    },
    NativeKind {
        key: "limitrange",
        kind: "LimitRange",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.LimitRange",
        blurb: "Default/min/max resource constraints per object in a namespace",
    },
    NativeKind {
        key: "persistentvolume",
        kind: "PersistentVolume",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.PersistentVolume",
        blurb: "Cluster-wide storage resource provisioned by an admin",
    },
    NativeKind {
        key: "persistentvolumeclaim",
        kind: "PersistentVolumeClaim",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.PersistentVolumeClaim",
        blurb: "A user's request for storage from a PersistentVolume",
    },
    NativeKind {
        key: "deployment",
        kind: "Deployment",
        api_version: "apps/v1",
        definition: "io.k8s.api.apps.v1.Deployment",
        blurb: "Rolling-managed set of identical pods",
    },
    NativeKind {
        key: "job",
        kind: "Job",
        api_version: "batch/v1",
        definition: "io.k8s.api.batch.v1.Job",
        blurb: "Runs pods to completion, retries until successful",
    },
    NativeKind {
        key: "cronjob",
        kind: "CronJob",
        api_version: "batch/v1",
        definition: "io.k8s.api.batch.v1.CronJob",
        blurb: "Runs Jobs on a cron schedule",
    },
    // the user asked for "PodDistributionBudget" — the actual resource is
    // PodDisruptionBudget (policy/v1)
    NativeKind {
        key: "poddisruptionbudget",
        kind: "PodDisruptionBudget",
        api_version: "policy/v1",
        definition: "io.k8s.api.policy.v1.PodDisruptionBudget",
        blurb: "How many replicas may be down during voluntary disruptions",
    },
    NativeKind {
        key: "role",
        kind: "Role",
        api_version: "rbac.authorization.k8s.io/v1",
        definition: "io.k8s.api.rbac.v1.Role",
        blurb: "Namespaced RBAC permission rules",
    },
    NativeKind {
        key: "clusterrole",
        kind: "ClusterRole",
        api_version: "rbac.authorization.k8s.io/v1",
        definition: "io.k8s.api.rbac.v1.ClusterRole",
        blurb: "Cluster-wide RBAC permission rules",
    },
    NativeKind {
        key: "rolebinding",
        kind: "RoleBinding",
        api_version: "rbac.authorization.k8s.io/v1",
        definition: "io.k8s.api.rbac.v1.RoleBinding",
        blurb: "Grants a Role/ClusterRole to subjects in a namespace",
    },
    NativeKind {
        key: "clusterrolebinding",
        kind: "ClusterRoleBinding",
        api_version: "rbac.authorization.k8s.io/v1",
        definition: "io.k8s.api.rbac.v1.ClusterRoleBinding",
        blurb: "Grants a ClusterRole cluster-wide to subjects",
    },
    NativeKind {
        key: "ingress",
        kind: "Ingress",
        api_version: "networking.k8s.io/v1",
        definition: "io.k8s.api.networking.v1.Ingress",
        blurb: "HTTP(S) routing from outside the cluster to services",
    },
    NativeKind {
        key: "networkpolicy",
        kind: "NetworkPolicy",
        api_version: "networking.k8s.io/v1",
        definition: "io.k8s.api.networking.v1.NetworkPolicy",
        blurb: "Allowed network traffic flows for pods",
    },
    NativeKind {
        key: "storageclass",
        kind: "StorageClass",
        api_version: "storage.k8s.io/v1",
        definition: "io.k8s.api.storage.v1.StorageClass",
        blurb: "Parameters for dynamically provisioned PersistentVolumes",
    },
    NativeKind {
        key: "mutatingwebhookconfiguration",
        kind: "MutatingWebhookConfiguration",
        api_version: "admissionregistration.k8s.io/v1",
        definition: "io.k8s.api.admissionregistration.v1.MutatingWebhookConfiguration",
        blurb: "Registers mutating admission webhooks",
    },
    NativeKind {
        key: "validatingwebhookconfiguration",
        kind: "ValidatingWebhookConfiguration",
        api_version: "admissionregistration.k8s.io/v1",
        definition: "io.k8s.api.admissionregistration.v1.ValidatingWebhookConfiguration",
        blurb: "Registers validating admission webhooks",
    },
    NativeKind {
        key: "validatingadmissionpolicy",
        kind: "ValidatingAdmissionPolicy",
        api_version: "admissionregistration.k8s.io/v1",
        definition: "io.k8s.api.admissionregistration.v1.ValidatingAdmissionPolicy",
        blurb: "Cluster-wide in-tree policy: CEL validations on admission requests",
    },
    // ---- Native Configuration section (menu override: section_for) ----
    NativeKind {
        key: "resourcequota",
        kind: "ResourceQuota",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.ResourceQuota",
        blurb: "Hard limits on aggregate resource consumption per namespace",
    },
    NativeKind {
        key: "priorityclass",
        kind: "PriorityClass",
        api_version: "scheduling.k8s.io/v1",
        definition: "io.k8s.api.scheduling.v1.PriorityClass",
        blurb: "Maps a priority value to a class name for pod scheduling",
    },
    NativeKind {
        key: "ingressclass",
        kind: "IngressClass",
        api_version: "networking.k8s.io/v1",
        definition: "io.k8s.api.networking.v1.IngressClass",
        blurb: "The class of controller implementing an Ingress",
    },
    NativeKind {
        key: "runtimeclass",
        kind: "RuntimeClass",
        api_version: "node.k8s.io/v1",
        definition: "io.k8s.api.node.v1.RuntimeClass",
        blurb: "Selects the container runtime configuration for a pod",
    },
    NativeKind {
        key: "service",
        kind: "Service",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.Service",
        blurb: "Stable virtual IP/DNS exposing a set of pods",
    },
    NativeKind {
        key: "endpoints",
        kind: "Endpoints",
        api_version: "v1",
        definition: "io.k8s.api.core.v1.Endpoints",
        blurb: "Legacy addresses backing a Service (superseded by EndpointSlice)",
    },
    NativeKind {
        key: "endpointslice",
        kind: "EndpointSlice",
        api_version: "discovery.k8s.io/v1",
        definition: "io.k8s.api.discovery.v1.EndpointSlice",
        blurb: "Scalable list of network endpoints backing a Service",
    },
    NativeKind {
        key: "lease",
        kind: "Lease",
        api_version: "coordination.k8s.io/v1",
        definition: "io.k8s.api.coordination.v1.Lease",
        blurb: "Heartbeat/lock object for leader election and node lifecycle",
    },
    NativeKind {
        key: "apiservice",
        kind: "APIService",
        api_version: "apiregistration.k8s.io/v1",
        definition: "io.k8s.kube-aggregator.pkg.apis.apiregistration.v1.APIService",
        blurb: "Registers an aggregated API server under a group/version",
    },
    NativeKind {
        key: "csidriver",
        kind: "CSIDriver",
        api_version: "storage.k8s.io/v1",
        definition: "io.k8s.api.storage.v1.CSIDriver",
        blurb: "Cluster-wide registration of a CSI driver and its capabilities",
    },
    NativeKind {
        key: "csinode",
        kind: "CSINode",
        api_version: "storage.k8s.io/v1",
        definition: "io.k8s.api.storage.v1.CSINode",
        blurb: "Per-node CSI driver topology information",
    },
    NativeKind {
        key: "volumeattachment",
        kind: "VolumeAttachment",
        api_version: "storage.k8s.io/v1",
        definition: "io.k8s.api.storage.v1.VolumeAttachment",
        blurb: "Attaches a volume to a node via a CSI driver",
    },
    NativeKind {
        key: "horizontalpodautoscaler",
        kind: "HorizontalPodAutoscaler",
        api_version: "autoscaling/v2",
        definition: "io.k8s.api.autoscaling.v2.HorizontalPodAutoscaler",
        blurb: "Automatically scales a workload from observed metrics",
    },
    // ---- newer native families (still plain "Native Kubernetes" kinds) ----
    NativeKind {
        key: "resourceclaim",
        kind: "ResourceClaim",
        api_version: "resource.k8s.io/v1beta1",
        definition: "io.k8s.api.resource.v1beta1.ResourceClaim",
        blurb: "A workload's request for devices from a driver-allocated pool (DRA)",
    },
    NativeKind {
        key: "resourceclaimtemplate",
        kind: "ResourceClaimTemplate",
        api_version: "resource.k8s.io/v1beta1",
        definition: "io.k8s.api.resource.v1beta1.ResourceClaimTemplate",
        blurb: "Template for creating ResourceClaims alongside pods (DRA)",
    },
    NativeKind {
        key: "resourceslice",
        kind: "ResourceSlice",
        api_version: "resource.k8s.io/v1beta1",
        definition: "io.k8s.api.resource.v1beta1.ResourceSlice",
        blurb: "A driver's published inventory of allocatable devices (DRA)",
    },
    NativeKind {
        key: "deviceclass",
        kind: "DeviceClass",
        api_version: "resource.k8s.io/v1beta1",
        definition: "io.k8s.api.resource.v1beta1.DeviceClass",
        blurb: "Vendor-specific selectors and config for a class of devices (DRA)",
    },
    NativeKind {
        key: "storageversionmigration",
        kind: "StorageVersionMigration",
        api_version: "storagemigration.k8s.io/v1alpha1",
        definition: "io.k8s.api.storagemigration.v1alpha1.StorageVersionMigration",
        blurb: "Requests migration of stored objects to the latest storage version",
    },
    NativeKind {
        key: "mutatingadmissionpolicy",
        kind: "MutatingAdmissionPolicy",
        api_version: "admissionregistration.k8s.io/v1alpha1",
        definition: "io.k8s.api.admissionregistration.v1alpha1.MutatingAdmissionPolicy",
        blurb: "Cluster-wide in-tree policy: CEL mutations on admission requests",
    },
    NativeKind {
        key: "mutatingadmissionpolicybinding",
        kind: "MutatingAdmissionPolicyBinding",
        api_version: "admissionregistration.k8s.io/v1alpha1",
        definition: "io.k8s.api.admissionregistration.v1alpha1.MutatingAdmissionPolicyBinding",
        blurb: "Binds a MutatingAdmissionPolicy to matched resources with params",
    },
];

/// File name the extracted schema is written to (and bundled from).
pub fn bundled_filename(key: &str) -> String {
    format!("native_{key}.yaml")
}

/// Extracts every registered native kind from the OpenAPI spec (`swagger.json`
/// contents) into `out`. Each output file is a minimal CRD-shaped wrapper:
/// `spec.group`/`spec.names.kind`/`spec.versions[0].schema.openAPIV3Schema`
/// with all `$ref`s inlined, so `schema::parse` handles it like any CRD.
pub fn extract(swagger: &str, out: &Path) -> Result<()> {
    let doc: J = serde_json::from_str(swagger).context("parsing swagger.json")?;
    let defs = doc
        .get("definitions")
        .and_then(J::as_object)
        .context("swagger.json has no definitions object")?;

    for k in NATIVE {
        let def = defs
            .get(k.definition)
            .with_context(|| format!("definition {} not found", k.definition))?;
        let mut stack = vec![k.definition.to_string()];
        let root = inline(def, defs, &mut stack)?;

        // The definition describes the whole object (apiVersion/kind/metadata/
        // spec/...). Keep the editable fields: spec plus any root-level
        // content fields (ConfigMap.data, Role.rules, …). metadata is
        // hand-modelled by the parser, apiVersion/kind/status are
        // regenerated or server-owned.
        let mut properties = Map::new();
        if let Some(props) = root.get("properties").and_then(J::as_object) {
            for (name, node) in props {
                if matches!(name.as_str(), "apiVersion" | "kind" | "metadata" | "status") {
                    continue;
                }
                properties.insert(name.clone(), node.clone());
            }
        }
        if properties.is_empty() {
            anyhow::bail!("{} has no editable root fields", k.kind);
        }

        let (group, version) = match k.api_version.rsplit_once('/') {
            Some((g, v)) => (g, v),
            None => ("", k.api_version), // core group: "v1"
        };
        let crd = json!({
            "apiVersion": "apiextensions.k8s.io/v1",
            "kind": "CustomResourceDefinition",
            "spec": {
                "group": group,
                "names": { "kind": k.kind },
                "versions": [{
                    "name": version,
                    "schema": { "openAPIV3Schema": {
                        "description": root.get("description").cloned().unwrap_or(json!("")),
                        "properties": J::Object(properties),
                        "required": root.get("required").cloned().unwrap_or(json!([])),
                    }},
                }],
            },
        });

        let yaml =
            serde_yaml::to_string(&crd).with_context(|| format!("serializing {}", k.kind))?;
        let dest = out.join(bundled_filename(k.key));
        std::fs::write(&dest, &yaml).with_context(|| format!("writing {}", dest.display()))?;
        println!("  wrote {} ({} bytes)", dest.display(), yaml.len());
    }
    Ok(())
}

/// Recursively copies a schema fragment, replacing each `$ref` with the
/// referenced definition inlined. A definition that (indirectly) contains
/// itself is cut at the second occurrence with an empty object — Kubernetes
/// object graphs are acyclic in practice, so this is only a guard.
fn inline(v: &J, defs: &Map<String, J>, stack: &mut Vec<String>) -> Result<J> {
    match v {
        J::Object(o) => {
            if let Some(r) = o.get("$ref").and_then(J::as_str) {
                let name = r.strip_prefix("#/definitions/").unwrap_or(r);
                if stack.iter().any(|s| s == name) {
                    return Ok(json!({}));
                }
                let def = defs
                    .get(name)
                    .with_context(|| format!("unknown definition {name}"))?;
                stack.push(name.to_string());
                let out = inline(def, defs, stack);
                stack.pop();
                return out;
            }
            // int-or-string: OpenAPI 2.0 spells it as format: "int-or-string"
            // or an anyOf of integer/string — normalize to the x-kubernetes
            // extension the parser recognizes.
            if o.get("format").and_then(J::as_str) == Some("int-or-string")
                || is_int_or_string_anyof(o)
            {
                let mut m = Map::new();
                m.insert("x-kubernetes-int-or-string".into(), json!(true));
                if let Some(d) = o.get("description") {
                    m.insert("description".into(), d.clone());
                }
                return Ok(J::Object(m));
            }
            let mut m = Map::new();
            for (k, val) in o {
                m.insert(k.clone(), inline(val, defs, stack)?);
            }
            Ok(J::Object(m))
        }
        J::Array(a) => Ok(J::Array(
            a.iter()
                .map(|x| inline(x, defs, stack))
                .collect::<Result<Vec<_>>>()?,
        )),
        scalar => Ok(scalar.clone()),
    }
}

fn is_int_or_string_anyof(o: &Map<String, J>) -> bool {
    let Some(any) = o.get("anyOf").and_then(J::as_array) else {
        return false;
    };
    let mut has_int = false;
    let mut has_str = false;
    for a in any {
        match a.get("type").and_then(J::as_str) {
            Some("integer") => has_int = true,
            Some("string") => has_str = true,
            _ => {}
        }
    }
    has_int && has_str && any.len() == 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_grouping() {
        // defined in schema/mod.rs; sanity here for the native registry
        assert!(!NATIVE.is_empty());
        assert!(NATIVE.iter().any(|k| k.kind == "PodDisruptionBudget"));
    }

    #[test]
    fn inlines_refs_and_int_or_string() {
        let swagger = r##"{
            "definitions": {
                "io.k8s.api.core.v1.Pod": {
                    "description": "A pod.",
                    "properties": {
                        "spec": { "$ref": "#/definitions/io.k8s.api.core.v1.PodSpec" }
                    }
                },
                "io.k8s.api.core.v1.PodSpec": {
                    "required": ["containers"],
                    "properties": {
                        "containers": { "type": "array", "items": { "type": "string" } },
                        "restartPolicy": { "type": "string" }
                    }
                },
                "io.k8s.apimachinery.pkg.util.intstr.IntOrString": {
                    "anyOf": [
                        { "type": "integer" },
                        { "type": "string" }
                    ],
                    "x-kubernetes-int-or-string": true
                },
                "io.k8s.api.core.v1.QuantityHolder": {
                    "properties": {
                        "q": { "format": "int-or-string", "type": "string" },
                        "r": { "$ref": "#/definitions/io.k8s.apimachinery.pkg.util.intstr.IntOrString" }
                    }
                }
            }
        }"##;
        let doc: J = serde_json::from_str(swagger).unwrap();
        let defs = doc["definitions"].as_object().unwrap();
        let mut stack = vec!["io.k8s.api.core.v1.QuantityHolder".to_string()];
        let root = inline(&defs["io.k8s.api.core.v1.QuantityHolder"], defs, &mut stack).unwrap();
        // format-style int-or-string normalized
        assert!(root["properties"]["q"]["x-kubernetes-int-or-string"]
            .as_bool()
            .unwrap());
        // $ref-style int-or-string normalized after inlining
        assert!(root["properties"]["r"]["x-kubernetes-int-or-string"]
            .as_bool()
            .unwrap());

        let mut stack = vec!["io.k8s.api.core.v1.Pod".to_string()];
        let pod = inline(&defs["io.k8s.api.core.v1.Pod"], defs, &mut stack).unwrap();
        // spec $ref was inlined
        assert_eq!(
            pod["properties"]["spec"]["properties"]["containers"]["type"],
            "array"
        );
    }

    #[test]
    fn cyclic_refs_are_cut() {
        let swagger = r##"{
            "definitions": {
                "a": { "properties": { "b": { "$ref": "#/definitions/b" } } },
                "b": { "properties": { "a": { "$ref": "#/definitions/a" } } }
            }
        }"##;
        let doc: J = serde_json::from_str(swagger).unwrap();
        let defs = doc["definitions"].as_object().unwrap();
        let mut stack = vec!["a".to_string()];
        let a = inline(&defs["a"], defs, &mut stack).unwrap();
        assert_eq!(a["properties"]["b"]["properties"]["a"], json!({}));
    }
}
