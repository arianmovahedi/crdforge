use crdforge::emit;
use crdforge::schema::{load_crd, FieldKind};
use serde_json::json;

fn child<'a>(dir: &'a crdforge::schema::Directive, name: &str) -> &'a crdforge::schema::Directive {
    dir.kind
        .object_children()
        .and_then(|c| c.iter().find(|c| c.name == name))
        .unwrap_or_else(|| panic!("child {name} not found"))
}

#[test]
fn cluster_schema_parses() {
    let crd = load_crd("cluster").unwrap();
    assert_eq!(crd.kind, "Cluster");
    assert_eq!(crd.api_version, "postgresql.cnpg.io/v1");

    let children = crd.root.kind.object_children().unwrap();
    let names: Vec<&str> = children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["metadata", "spec"]);

    let spec = child(&crd.root, "spec");
    let instances = child(spec, "instances");
    assert!(matches!(instances.kind, FieldKind::Integer));
    assert_eq!(instances.default.as_deref(), Some("1"));

    // storage object with size/storageClass
    let storage = child(spec, "storage");
    assert!(matches!(storage.kind, FieldKind::Object { .. }));
    let size = child(storage, "size");
    assert!(matches!(size.kind, FieldKind::Str { .. }));
    assert!(child(storage, "storageClass").name == "storageClass");

    // enum with default: spec.backup.target
    let backup = child(spec, "backup");
    let target = child(backup, "target");
    match &target.kind {
        FieldKind::Enum { values } => {
            assert!(values.contains(&"primary".to_string()));
            assert!(values.contains(&"prefer-standby".to_string()));
        }
        other => panic!("expected enum, got {other:?}"),
    }
    assert_eq!(target.default.as_deref(), Some("prefer-standby"));

    // array of objects with a required child: spec.externalClusters items.name
    let external = child(spec, "externalClusters");
    match &external.kind {
        FieldKind::Array { item, .. } => match &**item {
            FieldKind::Object { children } => {
                let name = children.iter().find(|c| c.name == "name").unwrap();
                assert!(name.required);
            }
            other => panic!("expected object items, got {other:?}"),
        },
        other => panic!("expected array, got {other:?}"),
    }

    // map kind: spec.postgresql.parameters
    let postgresql = child(spec, "postgresql");
    let parameters = child(postgresql, "parameters");
    assert!(matches!(parameters.kind, FieldKind::Map { .. }));

    // int-or-string quantity: spec.resources.claims[].divisor or ephemeral volumes
    let eph = child(spec, "ephemeralVolumesSizeLimit");
    if let FieldKind::Object { children } = &eph.kind {
        let shm = children.iter().find(|c| c.name == "shm").unwrap();
        assert!(matches!(shm.kind, FieldKind::Quantity));
    } else {
        panic!("ephemeralVolumesSizeLimit not an object");
    }
}

#[test]
fn all_bundled_crds_parse() {
    for b in crdforge::schema::BUNDLED {
        let crd = load_crd(b.key).unwrap_or_else(|e| panic!("{}: {e}", b.key));
        assert_eq!(crd.kind, b.label);
        assert_eq!(crd.api_version, b.api_version);
        assert!(crd.root.kind.object_children().is_some());
    }
}

#[test]
fn vault_crds_parse() {
    // bank-vaults operator (schema present, though this CRD ships no field
    // descriptions — the tooltip falls back to types and structure)
    let crd = load_crd("vault").unwrap();
    assert_eq!(crd.kind, "Vault");
    assert_eq!(crd.api_version, "vault.banzaicloud.com/v1alpha1");
    let spec = child(&crd.root, "spec");
    assert!(child(spec, "size").name == "size");

    // HashiCorp Vault Secrets Operator: fully documented
    let crd = load_crd("vaultstaticsecret").unwrap();
    assert_eq!(crd.kind, "VaultStaticSecret");
    assert_eq!(crd.api_version, "secrets.hashicorp.com/v1beta1");
    let spec = child(&crd.root, "spec");
    // enums exist, e.g. spec.type: kv-v1/kv-v2
    match &child(spec, "type").kind {
        crdforge::schema::FieldKind::Enum { values } => {
            assert!(values.iter().any(|v| v == "kv-v2"));
        }
        other => panic!("expected enum for spec.type, got {other:?}"),
    }
    // documentation is non-empty for a documented field
    assert!(!child(spec, "mount").description.is_empty());
}

#[test]
fn additional_cnpg_crds_parse() {
    for (key, kind) in [
        ("database", "Database"),
        ("databaserole", "DatabaseRole"),
        ("failoverquorum", "FailoverQuorum"),
        ("publication", "Publication"),
        ("subscription", "Subscription"),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.kind, kind);
        assert_eq!(crd.api_version, "postgresql.cnpg.io/v1");
    }
    let crd = load_crd("database").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "cluster"));
}

#[test]
fn import_matches_and_edits() {
    let dir = std::env::temp_dir().join("crdforge-test-import");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cluster.yaml");
    std::fs::write(
        &path,
        "apiVersion: postgresql.cnpg.io/v1\nkind: Cluster\nmetadata:\n  name: existing\nspec:\n  instances: 5\n  unknownExtra: hello\n",
    )
    .unwrap();

    let imported = &crdforge::import::import_file(&path).unwrap()[0];
    assert_eq!(imported.crd_key, "cluster");
    assert_eq!(imported.values["metadata"]["name"], "existing");
    assert_eq!(imported.values["spec"]["instances"], 5);

    // imported values survive an emit round-trip, including fields that are
    // not in the bundled schema
    let crd = load_crd("cluster").unwrap();
    let yaml = emit::emit_manifest(&crd, &imported.values);
    assert!(yaml.contains("instances: 5"));
    assert!(yaml.contains("unknownExtra: hello"));

    // unsupported kind is rejected with guidance (StatefulSet is a real
    // Kubernetes kind we deliberately don't bundle)
    let err = crdforge::import::import_str(
        "apiVersion: apps/v1\nkind: StatefulSet\nmetadata:\n  name: x\n",
    )
    .unwrap_err();
    assert!(err.to_string().contains("unsupported resource StatefulSet"));

    // Vault manifests import too
    let imported = &crdforge::import::import_str(
        "apiVersion: vault.banzaicloud.com/v1alpha1\nkind: Vault\nmetadata:\n  name: v\nspec:\n  size: 3\n",
    )
    .unwrap()[0];
    assert_eq!(imported.crd_key, "vault");
    assert_eq!(imported.values["spec"]["size"], 3);
}

#[test]
fn import_loads_every_document_of_a_multi_doc_file() {
    let text = "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: alpha\ndata:\n  greeting: hello\n---\napiVersion: postgresql.cnpg.io/v1\nkind: Cluster\nmetadata:\n  name: db\nspec:\n  instances: 3\n";
    let docs = crdforge::import::import_str(text).unwrap();
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].crd_key, "configmap");
    assert_eq!(docs[0].values["data"]["greeting"], "hello");
    assert_eq!(docs[1].crd_key, "cluster");
    assert_eq!(docs[1].values["spec"]["instances"], 3);

    // a document that cannot be matched refuses the whole load — silently
    // dropping one on write-back would lose the user's file content
    let bad = format!(
        "{text}---\napiVersion: apps/v1\nkind: StatefulSet\nmetadata:\n  name: web\n"
    );
    let err = crdforge::import::import_str(&bad).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("document 3 of the file"), "got: {msg}");
    assert!(msg.contains("StatefulSet"));

    // a file whose every document is fine but that has no recognizable
    // content is still an error
    let err = crdforge::import::import_str("---\n---\n").unwrap_err();
    assert!(err.to_string().contains("no YAML documents"));

    // leading/trailing `---` markers are not documents
    let padded = format!("---\n{text}\n---\n");
    assert_eq!(crdforge::import::import_str(&padded).unwrap().len(), 2);
}

#[test]
fn edit_file_opens_every_document_for_switching() {
    let dir = std::env::temp_dir().join("crdforge-test-edit-multi");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("multi.yaml");
    std::fs::write(
        &path,
        "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: alpha\ndata:\n  greeting: hello\n---\napiVersion: v1\nkind: Secret\nmetadata:\n  name: beta\ntype: Opaque\n",
    )
    .unwrap();

    let mut app = crdforge::tui::App::new();
    app.edit_file(&path).unwrap();

    // the last document opens for editing; the first queues in file order
    assert_eq!(app.crd.as_ref().unwrap().kind, "Secret");
    assert_eq!(app.staged.len(), 1);
    assert_eq!(app.docs_count(), 2);
    let kinds: Vec<&str> = app.all_docs().iter().map(|(c, _)| c.kind.as_str()).collect();
    assert_eq!(kinds, vec!["ConfigMap", "Secret"]);
    // the imported file is the default write-back path, and the footer says
    // the documents can be switched
    assert_eq!(app.default_manifest_path(), path.display().to_string());
    assert!(app.message.is_some());

    // a single-document file still imports as before: nothing queued
    let single = dir.join("one.yaml");
    std::fs::write(
        &single,
        "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: solo\ndata:\n  k: v\n",
    )
    .unwrap();
    let mut app = crdforge::tui::App::new();
    app.edit_file(&single).unwrap();
    assert_eq!(app.crd.as_ref().unwrap().kind, "ConfigMap");
    assert!(app.staged.is_empty());
    assert_eq!(app.docs_count(), 1);
}

#[test]
fn emit_without_comments_is_clean_but_identical() {
    let crd = load_crd("cluster").unwrap();
    let values = serde_json::json!({
        "metadata": { "name": "clean-db" },
        "spec": { "instances": 2, "storage": { "size": "5Gi" } },
    });
    let clean = emit::emit_manifest_opts(&crd, &values, false);
    assert!(!clean.contains('#'));
    assert!(clean.contains("instances: 2"));
    assert!(clean.contains("size: 5Gi"));
    // stripping comments must not change the parsed content
    let with = emit::emit_manifest_opts(&crd, &values, true);
    let a: serde_json::Value = serde_yaml::from_str(&clean).unwrap();
    let b: serde_json::Value = serde_yaml::from_str(&with).unwrap();
    assert_eq!(a, b);
}

#[test]
fn emit_produces_documented_yaml() {
    let crd = load_crd("cluster").unwrap();
    let values = json!({
        "metadata": { "name": "my-db" },
        "spec": {
            "instances": 3,
            "storage": { "size": "10Gi" },
            "postgresql": { "parameters": { "shared_buffers": "1GB" } },
            "env": [
                { "name": "FOO", "value": "bar" },
                { "name": "true" }
            ]
        }
    });
    let yaml = emit::emit_manifest(&crd, &values);
    assert!(yaml.contains("apiVersion: postgresql.cnpg.io/v1"));
    assert!(yaml.contains("kind: Cluster"));
    assert!(yaml.contains("# Name of the resource"));
    assert!(yaml.contains("name: my-db"));
    assert!(yaml.contains("# Number of instances required in the cluster"));
    assert!(yaml.contains("instances: 3"));
    assert!(yaml.contains("size: 10Gi"));
    // env item alignment: dash line then aligned key
    assert!(yaml.contains("- name: FOO"));
    assert!(yaml.contains("  value: bar"));
    // string that looks like a bool must be quoted
    assert!(yaml.contains("name: \"true\""));
    // map emission
    assert!(yaml.contains("shared_buffers: 1GB"));

    // round-trip: the emitted YAML parses back to the same values, plus the
    // apiVersion/kind header the emitter adds
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    let mut expected = values.clone();
    expected["apiVersion"] = json!("postgresql.cnpg.io/v1");
    expected["kind"] = json!("Cluster");
    assert_eq!(parsed, expected);
}

#[test]
fn validate_flags_missing_required() {
    let crd = load_crd("cluster").unwrap();
    // nothing set: metadata.name is required
    let warns = emit::validate(&crd, &json!({}));
    assert!(warns.iter().any(|w| w.contains("metadata.name")));

    // entered array item with a missing required child
    let warns = emit::validate(
        &crd,
        &json!({ "spec": { "externalClusters": [ { "barmanObjectStore": { "destinationPath": "s3://x" } } ] } }),
    );
    assert!(
        warns
            .iter()
            .any(|w| w == "spec.externalClusters[0].name is required"),
        "warnings: {warns:?}"
    );

    // complete object: no warnings
    let warns = emit::validate(
        &crd,
        &json!({ "metadata": { "name": "x" }, "spec": { "externalClusters": [ { "name": "ext" } ] } }),
    );
    assert!(warns.is_empty(), "warnings: {warns:?}");
}

#[test]
fn scalar_quoting() {
    assert_eq!(emit::scalar(&json!("plain")), "plain");
    assert_eq!(emit::scalar(&json!("")), "\"\"");
    assert_eq!(emit::scalar(&json!("true")), "\"true\"");
    assert_eq!(emit::scalar(&json!("42")), "\"42\"");
    assert_eq!(emit::scalar(&json!(42)), "42");
    assert_eq!(emit::scalar(&json!(true)), "true");
    assert_eq!(emit::scalar(&json!("10Gi")), "10Gi");
    assert_eq!(emit::scalar(&json!("key: value")), "\"key: value\"");
}

#[test]
fn native_kinds_parse() {
    // Pod: core group apiVersion is just "v1" (no empty group prefix)
    let crd = load_crd("pod").unwrap();
    assert_eq!(crd.kind, "Pod");
    assert_eq!(crd.api_version, "v1");
    let spec = child(&crd.root, "spec");
    // containers: required array of objects with required name/image children
    let containers = child(spec, "containers");
    assert!(containers.required);
    match &containers.kind {
        FieldKind::Array { item, .. } => {
            let names: Vec<&str> = item
                .object_children()
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            assert!(names.contains(&"name"));
            assert!(names.contains(&"image"));
            assert!(names.contains(&"resources"));
        }
        other => panic!("containers not an array: {other:?}"),
    }
    // int-or-string survived extraction (e.g. probe handler ports)
    fn has_quantity(d: &crdforge::schema::Directive) -> bool {
        match &d.kind {
            FieldKind::Quantity => true,
            FieldKind::Array { item, .. } | FieldKind::Map { value: item } => {
                has_quantity_kind(item)
            }
            FieldKind::Object { children } => children.iter().any(has_quantity),
            _ => false,
        }
    }
    fn has_quantity_kind(k: &FieldKind) -> bool {
        match k {
            FieldKind::Quantity => true,
            FieldKind::Array { item, .. } | FieldKind::Map { value: item } => {
                has_quantity_kind(item)
            }
            FieldKind::Object { children } => children.iter().any(has_quantity),
            _ => false,
        }
    }
    assert!(
        spec.kind
            .object_children()
            .unwrap()
            .iter()
            .any(has_quantity),
        "expected an int-or-string somewhere in PodSpec"
    );

    // Deployment: nested template → spec → containers survived $ref inlining
    let crd = load_crd("deployment").unwrap();
    assert_eq!(crd.api_version, "apps/v1");
    let template = child(child(&crd.root, "spec"), "template");
    assert!(template.required);
    let containers = child(child(template, "spec"), "containers");
    assert!(containers.required);

    // CronJob: jobTemplate → spec → template → spec → containers
    let crd = load_crd("cronjob").unwrap();
    let jt = child(child(&crd.root, "spec"), "jobTemplate");
    let tpl = child(child(jt, "spec"), "template");
    assert!(child(child(tpl, "spec"), "containers").required);

    // PodDisruptionBudget (policy/v1)
    let crd = load_crd("poddisruptionbudget").unwrap();
    assert_eq!(crd.api_version, "policy/v1");
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "minAvailable"));

    // ConfigMap: content fields live at the root, not under spec
    let crd = load_crd("configmap").unwrap();
    let root_names: Vec<&str> = crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(root_names.contains(&"data"));
    assert!(!root_names.contains(&"spec"));
    let data = crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .find(|c| c.name == "data")
        .unwrap();
    assert!(matches!(data.kind, FieldKind::Map { .. }));

    // Secret
    let crd = load_crd("secret").unwrap();
    let root_names: Vec<&str> = crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(root_names.contains(&"type") && root_names.contains(&"stringData"));

    // RBAC: rules at the root; roleRef required in RoleBinding
    let crd = load_crd("role").unwrap();
    assert_eq!(crd.api_version, "rbac.authorization.k8s.io/v1");
    assert!(crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "rules"));
    let crd = load_crd("rolebinding").unwrap();
    assert!(crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "roleRef" && c.required));

    // PV / PVC / LimitRange / ServiceAccount / Namespace all parse with the
    // right group
    for (key, api) in [
        ("persistentvolume", "v1"),
        ("persistentvolumeclaim", "v1"),
        ("limitrange", "v1"),
        ("serviceaccount", "v1"),
        ("namespace", "v1"),
        ("job", "batch/v1"),
        ("clusterrolebinding", "rbac.authorization.k8s.io/v1"),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.api_version, api, "{key}");
    }
}

#[test]
fn native_root_fields_round_trip() {
    // ConfigMap data sits at the root: import must keep it and emit must
    // write it back
    let imported = &crdforge::import::import_str(
        "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: cm\ndata:\n  key: value\n",
    )
    .unwrap()[0];
    assert_eq!(imported.crd_key, "configmap");
    assert_eq!(imported.values["data"]["key"], "value");

    let crd = load_crd("configmap").unwrap();
    let yaml = emit::emit_manifest(&crd, &imported.values);
    assert!(yaml.contains("data:"));
    assert!(yaml.contains("key: value"));
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed["data"]["key"], "value");

    // editing a Deployment also round-trips
    let imported = &crdforge::import::import_str(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: d\nspec:\n  replicas: 3\n  template:\n    spec:\n      containers:\n        - name: app\n          image: nginx\n",
    )
    .unwrap()[0];
    assert_eq!(imported.crd_key, "deployment");
    let crd = load_crd("deployment").unwrap();
    let yaml = emit::emit_manifest(&crd, &imported.values);
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed["spec"]["replicas"], 3);
    assert_eq!(
        parsed["spec"]["template"]["spec"]["containers"][0]["name"],
        "app"
    );
}

#[test]
fn menu_sections_group_by_api_version() {
    use crdforge::schema::{section, sections};

    assert_eq!(section("postgresql.cnpg.io/v1"), "CloudNativePG");
    assert_eq!(section("vault.banzaicloud.com/v1alpha1"), "HashiCorp Vault");
    assert_eq!(section("secrets.hashicorp.com/v1beta1"), "HashiCorp Vault");
    assert_eq!(section("gateway.networking.k8s.io/v1"), "Gateway API");
    assert_eq!(
        section("capsule.clastix.io/v1beta2"),
        "Capsule (multi-tenant Kubernetes)"
    );
    assert_eq!(
        section("keda.sh/v1alpha1"),
        "KEDA (event-driven autoscaler)"
    );
    assert_eq!(
        section("eventing.keda.sh/v1alpha1"),
        "KEDA (event-driven autoscaler)"
    );
    assert_eq!(section("cert-manager.io/v1"), "cert-manager");
    assert_eq!(section("acme.cert-manager.io/v1"), "cert-manager");
    assert_eq!(section("argoproj.io/v1alpha1"), "ArgoCD");
    assert_eq!(section("argocd-image-updater.argoproj.io/v1alpha1"), "ArgoCD");
    assert_eq!(section("kyverno.io/v1"), "Kyverno");
    assert_eq!(section("policies.kyverno.io/v1beta1"), "Kyverno");
    assert_eq!(section("wgpolicyk8s.io/v1alpha2"), "Kyverno");
    assert_eq!(section("reports.kyverno.io/v1"), "Kyverno");
    assert_eq!(section("monitoring.coreos.com/v1"), "Prometheus Operator");
    assert_eq!(section("monitoring.coreos.com/v1alpha1"), "Prometheus Operator");
    assert_eq!(section("jaegertracing.io/v1"), "Jaeger");
    assert_eq!(section("velero.io/v1"), "Velero");
    assert_eq!(section("velero.io/v2alpha1"), "Velero");
    assert_eq!(section("ceph.rook.io/v1"), "Rook Ceph");
    assert_eq!(section("objectbucket.io/v1alpha1"), "Rook Ceph");
    assert_eq!(section("elasticsearch.k8s.elastic.co/v1"), "Elastic (ECK)");
    assert_eq!(section("kibana.k8s.elastic.co/v1"), "Elastic (ECK)");
    assert_eq!(section("grafana.integreatly.org/v1beta1"), "Grafana Operator");
    assert_eq!(section("loki.grafana.com/v1"), "Loki Operator");
    assert_eq!(section("opentelemetry.io/v1beta1"), "OpenTelemetry");
    assert_eq!(section("opentelemetry.io/v1alpha1"), "OpenTelemetry");
    assert_eq!(section("cilium.io/v2"), "Cilium");
    // Argo Rollouts shares argoproj.io/v1alpha1 with ArgoCD: its section
    // comes from a key-level override, not from the apiVersion
    let find = |key: &str| crdforge::schema::BUNDLED.iter().find(|b| b.key == key).unwrap();
    assert_eq!(crdforge::schema::section_of(find("rollout")), "Argo Rollouts");
    assert_eq!(
        crdforge::schema::section_of(find("clusteranalysistemplate")),
        "Argo Rollouts"
    );
    assert_eq!(crdforge::schema::section_of(find("application")), "ArgoCD");
    assert_eq!(section("v1"), "Native Kubernetes");
    assert_eq!(section("apps/v1"), "Native Kubernetes");
    // newly added native families land in "Native Kubernetes" too —
    // configuration/extension kinds are not a separate section
    assert_eq!(section("resource.k8s.io/v1beta1"), "Native Kubernetes");
    assert_eq!(
        section("storagemigration.k8s.io/v1alpha1"),
        "Native Kubernetes"
    );
    assert_eq!(
        section("admissionregistration.k8s.io/v1alpha1"),
        "Native Kubernetes"
    );

    let secs = sections();
    let names: Vec<&str> = secs.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        vec![
            "CloudNativePG",
            "HashiCorp Vault",
            "Native Kubernetes",
            "Gateway API",
            "Capsule (multi-tenant Kubernetes)",
            "KEDA (event-driven autoscaler)",
            "cert-manager",
            "ArgoCD",
            "Argo Rollouts",
            "Kyverno",
            "Prometheus Operator",
            "Jaeger",
            "Velero",
            "Rook Ceph",
            "Elastic (ECK)",
            "Grafana Operator",
            "Loki Operator",
            "OpenTelemetry",
            "Cilium",
        ]
    );
    // every registry entry appears in exactly one section
    let total: usize = secs.iter().map(|(_, k)| k.len()).sum();
    assert_eq!(total, crdforge::schema::BUNDLED.len());
    // each section only holds kinds of its own apiVersion family (or, for the
    // key-overridden kinds, the section the override assigns them to)
    for (name, kinds) in &secs {
        for &i in kinds {
            assert_eq!(crdforge::schema::section_of(&crdforge::schema::BUNDLED[i]), *name);
        }
    }

    // the second batch of native kinds (ResourceQuota, Service, …) sits in
    // "Native Kubernetes" with the first — no separate configuration section
    let find = |key: &str| crdforge::schema::BUNDLED.iter().find(|b| b.key == key).unwrap();
    assert_eq!(section(find("resourcequota").api_version), "Native Kubernetes");
    assert_eq!(section(find("service").api_version), "Native Kubernetes");
    // and so do the third batch's apiVersion families (DRA, storage
    // migration, alpha admission policies)
    for api in [
        "resource.k8s.io/v1beta1",
        "storagemigration.k8s.io/v1alpha1",
        "admissionregistration.k8s.io/v1alpha1",
    ] {
        assert_eq!(section(api), "Native Kubernetes");
    }
}

#[test]
fn networking_and_admission_kinds_parse() {
    // Ingress / NetworkPolicy / StorageClass
    let crd = load_crd("ingress").unwrap();
    assert_eq!(crd.api_version, "networking.k8s.io/v1");
    let rules = child(child(&crd.root, "spec"), "rules");
    match &rules.kind {
        FieldKind::Array { item, .. } => {
            assert!(item.object_children().is_some());
        }
        other => panic!("ingress rules not an array: {other:?}"),
    }
    let crd = load_crd("networkpolicy").unwrap();
    assert!(child(child(&crd.root, "spec"), "podSelector").name == "podSelector");
    // StorageClass: content at the root (provisioner), no spec
    let crd = load_crd("storageclass").unwrap();
    let root_names: Vec<&str> = crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(root_names.contains(&"provisioner"));
    assert!(!root_names.contains(&"spec"));

    // Webhook configurations
    for (key, kind) in [
        (
            "mutatingwebhookconfiguration",
            "MutatingWebhookConfiguration",
        ),
        (
            "validatingwebhookconfiguration",
            "ValidatingWebhookConfiguration",
        ),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.kind, kind);
        assert_eq!(crd.api_version, "admissionregistration.k8s.io/v1");
        assert!(crd
            .root
            .kind
            .object_children()
            .unwrap()
            .iter()
            .any(|c| c.name == "webhooks"));
    }

    // ValidatingAdmissionPolicy: CEL fields
    let crd = load_crd("validatingadmissionpolicy").unwrap();
    assert_eq!(crd.kind, "ValidatingAdmissionPolicy");
    let spec = child(&crd.root, "spec");
    let validations = child(spec, "validations");
    match &validations.kind {
        FieldKind::Array { item, .. } => {
            let names: Vec<&str> = item
                .object_children()
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            assert!(names.contains(&"expression"));
            assert!(names.contains(&"message"));
            assert!(names.contains(&"messageExpression"));
            // the CEL expression field itself is a documented string
            let expr = item
                .object_children()
                .unwrap()
                .iter()
                .find(|c| c.name == "expression")
                .unwrap();
            assert!(matches!(expr.kind, FieldKind::Str { .. }));
            assert!(expr.description.contains("CEL"));
        }
        other => panic!("validations not an array: {other:?}"),
    }
}

#[test]
fn prometheus_operator_and_jaeger_crds_parse() {
    // every monitoring.coreos.com kind opens with the right kind/version
    for (key, kind, api) in [
        ("prometheus", "Prometheus", "monitoring.coreos.com/v1"),
        ("alertmanager", "Alertmanager", "monitoring.coreos.com/v1"),
        ("prometheusrule", "PrometheusRule", "monitoring.coreos.com/v1"),
        ("servicemonitor", "ServiceMonitor", "monitoring.coreos.com/v1"),
        ("podmonitor", "PodMonitor", "monitoring.coreos.com/v1"),
        ("probe", "Probe", "monitoring.coreos.com/v1"),
        ("thanosruler", "ThanosRuler", "monitoring.coreos.com/v1"),
        (
            "scrapeconfig",
            "ScrapeConfig",
            "monitoring.coreos.com/v1alpha1",
        ),
        (
            "prometheusagent",
            "PrometheusAgent",
            "monitoring.coreos.com/v1alpha1",
        ),
        (
            "alertmanagerconfig",
            "AlertmanagerConfig",
            "monitoring.coreos.com/v1alpha1",
        ),
        ("jaeger", "Jaeger", "jaegertracing.io/v1"),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.kind, kind, "kind of {key}");
        assert_eq!(crd.api_version, api, "apiVersion of {key}");
    }

    // Prometheus: documented replica count, and the monitors that feed it
    let crd = load_crd("prometheus").unwrap();
    let spec = child(&crd.root, "spec");
    let replicas = child(spec, "replicas");
    assert!(matches!(replicas.kind, FieldKind::Integer));
    assert!(!replicas.description.is_empty());
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"serviceMonitorSelector"));
    assert!(names.contains(&"ruleSelector"));

    // ServiceMonitor: endpoints array with an inner object
    let crd = load_crd("servicemonitor").unwrap();
    let spec = child(&crd.root, "spec");
    match &child(spec, "endpoints").kind {
        FieldKind::Array { item, .. } => {
            let names: Vec<&str> = item
                .object_children()
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            assert!(names.contains(&"port"));
            assert!(names.contains(&"interval"));
        }
        other => panic!("endpoints not an array: {other:?}"),
    }

    // PrometheusRule: rule groups
    let crd = load_crd("prometheusrule").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(matches!(child(spec, "groups").kind, FieldKind::Array { .. }));

    // ScrapeConfig: raw job_name + static configs
    let crd = load_crd("scrapeconfig").unwrap();
    let names: Vec<&str> = child(&crd.root, "spec")
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"jobName"));
    assert!(names.contains(&"staticConfigs"));

    // PrometheusAgent: remote-write only
    let crd = load_crd("prometheusagent").unwrap();
    let names: Vec<&str> = child(&crd.root, "spec")
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"remoteWrite"));

    // Jaeger: deployment strategy plus its component subtrees
    let crd = load_crd("jaeger").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(matches!(child(spec, "strategy").kind, FieldKind::Str { .. }));
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    for expected in ["allInOne", "agent", "storage", "collector", "query"] {
        assert!(names.contains(&expected), "jaeger spec.{expected}");
    }
}

#[test]
fn multiline_values_emit_as_block_scalars() {
    // a ConfigMap with a multi-line data value round-trips through a
    // YAML block scalar instead of an escaped "\n"
    let cm = load_crd("configmap").unwrap();
    let values = json!({
        "metadata": { "name": "conf" },
        "data": {
            "env.production": "ADMIN_PASS=ADMIN\nADMIN_USERNAME",
            "plain": "single line"
        }
    });
    let yaml = emit::emit_manifest(&cm, &values);
    assert!(yaml.contains("env.production: |-"), "{yaml}");
    assert!(yaml.contains("  ADMIN_PASS=ADMIN"), "{yaml}");
    assert!(yaml.contains("  ADMIN_USERNAME"), "{yaml}");
    assert!(yaml.contains("plain: single line"), "{yaml}");
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(
        parsed["data"]["env.production"],
        "ADMIN_PASS=ADMIN\nADMIN_USERNAME"
    );

    // a value that ends with a newline uses `|` (clip) and keeps it
    let values = json!({
        "metadata": { "name": "conf" },
        "data": { "script.sh": "echo hi\necho bye\n" }
    });
    let yaml = emit::emit_manifest(&cm, &values);
    assert!(yaml.contains("script.sh: |"), "{yaml}");
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed["data"]["script.sh"], "echo hi\necho bye\n");

    // comments-off path keeps the block intact too
    let (clean, _) = {
        let docs: Vec<(&crdforge::schema::Crd, &serde_json::Value)> = vec![(&cm, &values)];
        emit::render_docs(&docs, false)
    };
    assert!(clean.contains("script.sh: |"), "{clean}");
}

#[test]
fn imported_block_scalars_round_trip() {
    // editing a manifest that already contains block scalars: they parse
    // into multi-line strings and are written back as block scalars
    let imported = &crdforge::import::import_str(
        "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: edited\ndata:\n  env.production: |-\n    ADMIN_PASS=ADMIN\n    ADMIN_USERNAME\n",
    )
    .unwrap()[0];
    assert_eq!(
        imported.values["data"]["env.production"],
        "ADMIN_PASS=ADMIN\nADMIN_USERNAME"
    );

    let cm = load_crd("configmap").unwrap();
    let yaml = emit::emit_manifest(&cm, &imported.values);
    assert!(yaml.contains("env.production: |-"), "{yaml}");
    assert!(yaml.contains("  ADMIN_PASS=ADMIN"), "{yaml}");
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(
        parsed["data"]["env.production"],
        "ADMIN_PASS=ADMIN\nADMIN_USERNAME"
    );
}

#[test]
fn keda_and_certmanager_crds_parse() {
    // KEDA: all bundled CRDs parse at their storage version
    for b in crdforge::schema::BUNDLED
        .iter()
        .filter(|b| b.api_version.contains("keda"))
    {
        let crd = load_crd(b.key).unwrap();
        assert_eq!(crd.kind, b.label, "{}", b.key);
        assert!(
            crd.api_version == "keda.sh/v1alpha1" || crd.api_version == "eventing.keda.sh/v1alpha1"
        );
    }
    let crd = load_crd("scaledobject").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"minReplicaCount"), "{names:?}");
    assert!(names.contains(&"maxReplicaCount"), "{names:?}");
    assert!(names.contains(&"triggers"), "{names:?}");
    assert!(names.contains(&"scaleTargetRef"), "{names:?}");

    // cert-manager: all bundled CRDs parse, spot-check the two flagships
    for b in crdforge::schema::BUNDLED
        .iter()
        .filter(|b| b.api_version.contains("cert-manager"))
    {
        let crd = load_crd(b.key).unwrap();
        assert_eq!(crd.kind, b.label, "{}", b.key);
        assert!(
            crd.api_version == "cert-manager.io/v1" || crd.api_version == "acme.cert-manager.io/v1"
        );
    }
    let cert = load_crd("certificate").unwrap();
    let spec = child(&cert.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"secretName"), "{names:?}");
    assert!(names.contains(&"issuerRef"), "{names:?}");
    assert!(names.contains(&"dnsNames"), "{names:?}");

    let issuer = load_crd("issuer").unwrap();
    let spec = child(&issuer.root, "spec");
    assert!(
        spec.kind
            .object_children()
            .unwrap()
            .iter()
            .any(|c| c.name == "acme" || c.name == "ca" || c.name == "selfSigned"),
        "issuer has a concrete issuer type"
    );

    // a ScaledObject manifest round-trips through the emitter
    let values = json!({
        "metadata": { "name": "keda-so" },
        "spec": {
            "scaleTargetRef": { "name": "worker" },
            "minReplicaCount": 0,
            "maxReplicaCount": 5,
            "triggers": [ { "type": "kafka", "metadata": { "topic": "jobs" } } ]
        }
    });
    let yaml = emit::emit_manifest(&crd, &values);
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed["kind"], "ScaledObject");
    assert_eq!(parsed["spec"]["maxReplicaCount"], 5);
    assert_eq!(parsed["spec"]["triggers"][0]["type"], "kafka");

    // a Certificate manifest round-trips too
    let cv = json!({
        "metadata": { "name": "example-cert" },
        "spec": {
            "secretName": "example-tls",
            "dnsNames": [ "example.com" ],
            "issuerRef": { "name": "letsencrypt" }
        }
    });
    let yaml = emit::emit_manifest(&cert, &cv);
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed["kind"], "Certificate");
    assert_eq!(parsed["spec"]["secretName"], "example-tls");
}

#[test]
fn argocd_kyverno_and_native_config_parse() {
    // ArgoCD: every bundled kind parses at its storage version
    for b in crdforge::schema::BUNDLED
        .iter()
        .filter(|b| crdforge::schema::section(b.api_version) == "ArgoCD")
    {
        let crd = load_crd(b.key).unwrap();
        assert_eq!(crd.kind, b.label, "{}", b.key);
    }
    // the operator's ArgoCD kind stores at v1beta1 (v1alpha1 is listed first)
    let crd = load_crd("argocd").unwrap();
    assert_eq!(crd.api_version, "argoproj.io/v1beta1");
    // flagship spot-checks
    let crd = load_crd("application").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    for expected in ["source", "destination", "project", "syncPolicy"] {
        assert!(names.contains(&expected), "Application spec: {names:?}");
    }
    let crd = load_crd("applicationset").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "generators"));

    // Kyverno: every bundled kind parses at its storage version
    for b in crdforge::schema::BUNDLED
        .iter()
        .filter(|b| crdforge::schema::section(b.api_version) == "Kyverno")
    {
        let crd = load_crd(b.key).unwrap();
        assert_eq!(crd.kind, b.label, "{}", b.key);
    }
    // classic policy kinds carry rules; cleanup carries a schedule
    let crd = load_crd("clusterpolicy").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "rules"));
    let crd = load_crd("cleanuppolicy").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "schedule"));
    // the declarative API carries CEL validations
    let crd = load_crd("validatingpolicy").unwrap();
    let spec = child(&crd.root, "spec");
    let validations = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .find(|c| c.name == "validations")
        .unwrap();
    match &validations.kind {
        FieldKind::Array { item, .. } => {
            let names: Vec<&str> = item
                .object_children()
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            assert!(names.contains(&"expression"), "validations: {names:?}");
            assert!(names.contains(&"message"), "validations: {names:?}");
        }
        other => panic!("validatingpolicy validations not an array: {other:?}"),
    }
    // both PolicyException kinds are registered under distinct apiVersions
    // (kyverno.io/v2 and the declarative policies.kyverno.io/v1beta1)
    let pe = load_crd("policyexception").unwrap();
    assert_eq!(pe.api_version, "kyverno.io/v2");
    let pe_beta = load_crd("policyexceptionbeta").unwrap();
    assert_eq!(pe_beta.api_version, "policies.kyverno.io/v1beta1");

    // second batch of native kinds (registered after the first): all
    // parse and live in "Native Kubernetes" like the rest
    for key in [
        "resourcequota",
        "priorityclass",
        "ingressclass",
        "runtimeclass",
        "service",
        "endpoints",
        "endpointslice",
        "lease",
        "apiservice",
        "csidriver",
        "csinode",
        "volumeattachment",
        "horizontalpodautoscaler",
    ] {
        let crd = load_crd(key).unwrap();
        assert!(crd.root.kind.object_children().is_some(), "{key}");
    }
    let crd = load_crd("service").unwrap();
    assert_eq!(crd.api_version, "v1");
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "selector"));
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "ports"));
    let crd = load_crd("resourcequota").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(matches!(child(spec, "hard").kind, FieldKind::Map { .. }));
    let crd = load_crd("horizontalpodautoscaler").unwrap();
    assert_eq!(crd.api_version, "autoscaling/v2");
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    for expected in ["scaleTargetRef", "minReplicas", "maxReplicas"] {
        assert!(names.contains(&expected), "HPA spec: {names:?}");
    }
    // Endpoints keeps its content at the root (no spec), like ConfigMap
    let crd = load_crd("endpoints").unwrap();
    assert!(crd
        .root
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "subsets"));

    // third batch of native kinds — DRA, storage migration and the alpha
    // mutating admission policies: all parse, all in "Native Kubernetes"
    for (key, api) in [
        ("resourceclaim", "resource.k8s.io/v1beta1"),
        ("resourceclaimtemplate", "resource.k8s.io/v1beta1"),
        ("resourceslice", "resource.k8s.io/v1beta1"),
        ("deviceclass", "resource.k8s.io/v1beta1"),
        ("storageversionmigration", "storagemigration.k8s.io/v1alpha1"),
        ("mutatingadmissionpolicy", "admissionregistration.k8s.io/v1alpha1"),
        (
            "mutatingadmissionpolicybinding",
            "admissionregistration.k8s.io/v1alpha1",
        ),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.api_version, api, "{key}");
        assert!(
            crdforge::schema::section(&crd.api_version) == "Native Kubernetes",
            "{key}: {}",
            crd.api_version
        );
        assert!(crd.root.kind.object_children().is_some(), "{key}");
    }
    // spot-checks: the fields that make each new kind what it is
    let crd = load_crd("resourceclaim").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "devices"));
    let crd = load_crd("storageversionmigration").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "resource"));
    let crd = load_crd("mutatingadmissionpolicy").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "mutations"));
}

#[test]
fn gateway_and_capsule_crds_parse() {
    // Gateway API: fully documented, storage version v1
    for (key, api) in [
        ("gatewayclass", "gateway.networking.k8s.io/v1"),
        ("gateway", "gateway.networking.k8s.io/v1"),
        ("httproute", "gateway.networking.k8s.io/v1"),
        ("grpcroute", "gateway.networking.k8s.io/v1"),
        ("referencegrant", "gateway.networking.k8s.io/v1beta1"),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.api_version, api, "{key}");
    }
    let crd = load_crd("httproute").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "rules"));

    // Capsule: Tenant must parse at the storage version v1beta2 (its CRD
    // lists v1beta1 first — the parser has to follow `storage: true`)
    let crd = load_crd("tenant").unwrap();
    assert_eq!(crd.api_version, "capsule.clastix.io/v1beta2");
    let spec = child(&crd.root, "spec");
    assert!(spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .any(|c| c.name == "owners"));
    // every bundled Capsule CRD parses at its own storage version
    for b in crdforge::schema::BUNDLED
        .iter()
        .filter(|b| b.api_version.contains("capsule"))
    {
        let crd = load_crd(b.key).unwrap();
        assert_eq!(crd.kind, b.label, "{}", b.key);
        assert_eq!(crd.api_version, "capsule.clastix.io/v1beta2");
    }
}

#[test]
fn render_docs_joins_multiple_documents() {
    use crdforge::schema::Crd;
    use serde::Deserialize;
    let cluster = load_crd("cluster").unwrap();
    let secret = load_crd("secret").unwrap();
    let db = json!({ "metadata": { "name": "db" }, "spec": { "instances": 3 } });
    let sec = json!({ "metadata": { "name": "s" }, "type": "Opaque", "stringData": { "k": "v" } });
    let docs: Vec<(&Crd, &serde_json::Value)> = vec![(&cluster, &db), (&secret, &sec)];
    let (text, warns) = emit::render_docs(&docs, false);
    // both documents, in order, separated by a lone ---
    assert!(text.contains("kind: Cluster"));
    let first = text.find("kind: Cluster").unwrap();
    let second = text.find("kind: Secret").unwrap();
    assert!(first < second);
    assert!(text.contains("\n---\n"));
    // parses back as two YAML documents
    let parsed: Vec<serde_json::Value> = serde_yaml::Deserializer::from_str(&text)
        .map(|d| serde_json::Value::deserialize(d).unwrap())
        .collect();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0]["kind"], "Cluster");
    assert_eq!(parsed[1]["kind"], "Secret");
    assert_eq!(parsed[1]["stringData"]["k"], "v");
    assert!(warns.is_empty(), "warnings: {warns:?}");

    // warnings are prefixed per document when there are several
    // (Secret has no required root fields, so use the Cluster twice)
    let empty1 = json!({ "metadata": { "name": "db" } });
    let empty2 = json!({ "metadata": { "name": "db2" } });
    let docs_bad: Vec<(&Crd, &serde_json::Value)> = vec![(&cluster, &empty1), (&cluster, &empty2)];
    let (_, warns) = emit::render_docs(&docs_bad, false);
    assert!(
        warns.iter().any(|w| w.starts_with("doc 2: ")),
        "warnings: {warns:?}"
    );

    // single document: no separator, unprefixed warnings
    let (text, warns) = emit::render_docs(&docs[..1], false);
    assert!(!text.contains("---"));
    assert!(warns.iter().all(|w| !w.starts_with("doc ")));
}

#[test]
fn vap_manifest_edits_with_cel() {
    // a ValidatingAdmissionPolicy with a CEL expression round-trips
    let imported = &crdforge::import::import_str(
        "apiVersion: admissionregistration.k8s.io/v1\nkind: ValidatingAdmissionPolicy\nmetadata:\n  name: no-latest\nspec:\n  failurePolicy: Fail\n  validations:\n    - expression: \"object.spec.image.contains(':latest')\"\n      message: \"no :latest tags allowed\"\n",
    )
    .unwrap()[0];
    assert_eq!(imported.crd_key, "validatingadmissionpolicy");
    let expr = imported.values["spec"]["validations"][0]["expression"]
        .as_str()
        .unwrap();
    assert!(expr.contains(":latest"));

    let crd = load_crd("validatingadmissionpolicy").unwrap();
    let yaml = emit::emit_manifest(&crd, &imported.values);
    assert!(yaml.contains("expression:"));
    assert!(
        yaml.contains("contains(':latest')")
            || yaml.contains("contains(\\':latest\\')")
            || yaml.contains(":latest")
    );
    let parsed: serde_json::Value = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(
        parsed["spec"]["validations"][0]["message"],
        "no :latest tags allowed"
    );
}

#[test]
fn new_ecosystems_registry_matches() {
    // every kind of the eight new ecosystems opens with the kind and
    // apiVersion its registry entry declares
    for (key, kind, api) in [
        ("rollout", "Rollout", "argoproj.io/v1alpha1"),
        ("analysisrun", "AnalysisRun", "argoproj.io/v1alpha1"),
        ("analysistemplate", "AnalysisTemplate", "argoproj.io/v1alpha1"),
        ("clusteranalysistemplate", "ClusterAnalysisTemplate", "argoproj.io/v1alpha1"),
        ("experiment", "Experiment", "argoproj.io/v1alpha1"),
        ("rolloutplugin", "RolloutPlugin", "argoproj.io/v1alpha1"),
        ("velerobackup", "Backup", "velero.io/v1"),
        ("restore", "Restore", "velero.io/v1"),
        ("schedule", "Schedule", "velero.io/v1"),
        ("backupstoragelocation", "BackupStorageLocation", "velero.io/v1"),
        ("volumesnapshotlocation", "VolumeSnapshotLocation", "velero.io/v1"),
        ("backuprepository", "BackupRepository", "velero.io/v1"),
        ("deletebackuprequest", "DeleteBackupRequest", "velero.io/v1"),
        ("downloadrequest", "DownloadRequest", "velero.io/v1"),
        ("podvolumebackup", "PodVolumeBackup", "velero.io/v1"),
        ("podvolumerestore", "PodVolumeRestore", "velero.io/v1"),
        ("serverstatusrequest", "ServerStatusRequest", "velero.io/v1"),
        ("dataupload", "DataUpload", "velero.io/v2alpha1"),
        ("datadownload", "DataDownload", "velero.io/v2alpha1"),
        ("cephcluster", "CephCluster", "ceph.rook.io/v1"),
        ("cephblockpool", "CephBlockPool", "ceph.rook.io/v1"),
        ("cephblockpoolradosnamespace", "CephBlockPoolRadosNamespace", "ceph.rook.io/v1"),
        ("cephfilesystem", "CephFilesystem", "ceph.rook.io/v1"),
        ("cephfilesystemmirror", "CephFilesystemMirror", "ceph.rook.io/v1"),
        ("cephfilesystemsubvolumegroup", "CephFilesystemSubVolumeGroup", "ceph.rook.io/v1"),
        ("cephnfs", "CephNFS", "ceph.rook.io/v1"),
        ("cephnvmeofgateway", "CephNVMeOFGateway", "ceph.rook.io/v1"),
        ("cephobjectstore", "CephObjectStore", "ceph.rook.io/v1"),
        ("cephobjectstoreuser", "CephObjectStoreUser", "ceph.rook.io/v1"),
        ("cephobjectstoreaccount", "CephObjectStoreAccount", "ceph.rook.io/v1"),
        ("cephobjectzone", "CephObjectZone", "ceph.rook.io/v1"),
        ("cephobjectzonegroup", "CephObjectZoneGroup", "ceph.rook.io/v1"),
        ("cephobjectrealm", "CephObjectRealm", "ceph.rook.io/v1"),
        ("cephrbdmirror", "CephRBDMirror", "ceph.rook.io/v1"),
        ("cephclient", "CephClient", "ceph.rook.io/v1"),
        ("cephbucketnotification", "CephBucketNotification", "ceph.rook.io/v1"),
        ("cephbuckettopic", "CephBucketTopic", "ceph.rook.io/v1"),
        ("cephcosidriver", "CephCOSIDriver", "ceph.rook.io/v1"),
        ("objectbucketclaim", "ObjectBucketClaim", "objectbucket.io/v1alpha1"),
        ("objectbucket", "ObjectBucket", "objectbucket.io/v1alpha1"),
        ("elasticsearch", "Elasticsearch", "elasticsearch.k8s.elastic.co/v1"),
        ("kibana", "Kibana", "kibana.k8s.elastic.co/v1"),
        ("agent", "Agent", "agent.k8s.elastic.co/v1alpha1"),
        ("apmserver", "ApmServer", "apm.k8s.elastic.co/v1"),
        ("beat", "Beat", "beat.k8s.elastic.co/v1beta1"),
        ("logstash", "Logstash", "logstash.k8s.elastic.co/v1alpha1"),
        ("enterprisesearch", "EnterpriseSearch", "enterprisesearch.k8s.elastic.co/v1"),
        ("elasticmapsserver", "ElasticMapsServer", "maps.k8s.elastic.co/v1alpha1"),
        ("elasticsearchautoscaler", "ElasticsearchAutoscaler", "autoscaling.k8s.elastic.co/v1alpha1"),
        ("stackconfigpolicy", "StackConfigPolicy", "stackconfigpolicy.k8s.elastic.co/v1alpha1"),
        ("packageregistry", "PackageRegistry", "packageregistry.k8s.elastic.co/v1alpha1"),
        ("autoopsagentpolicy", "AutoOpsAgentPolicy", "autoops.k8s.elastic.co/v1alpha1"),
        ("grafana", "Grafana", "grafana.integreatly.org/v1beta1"),
        ("grafanadashboard", "GrafanaDashboard", "grafana.integreatly.org/v1beta1"),
        ("grafanadatasource", "GrafanaDatasource", "grafana.integreatly.org/v1beta1"),
        ("grafanaalertrulegroup", "GrafanaAlertRuleGroup", "grafana.integreatly.org/v1beta1"),
        ("grafanacontactpoint", "GrafanaContactPoint", "grafana.integreatly.org/v1beta1"),
        ("grafanafolder", "GrafanaFolder", "grafana.integreatly.org/v1beta1"),
        ("grafanalibrarypanel", "GrafanaLibraryPanel", "grafana.integreatly.org/v1beta1"),
        ("grafanamanifest", "GrafanaManifest", "grafana.integreatly.org/v1beta1"),
        ("grafanamutetiming", "GrafanaMuteTiming", "grafana.integreatly.org/v1beta1"),
        ("grafananotificationpolicy", "GrafanaNotificationPolicy", "grafana.integreatly.org/v1beta1"),
        ("grafananotificationpolicyroute", "GrafanaNotificationPolicyRoute", "grafana.integreatly.org/v1beta1"),
        ("grafananotificationtemplate", "GrafanaNotificationTemplate", "grafana.integreatly.org/v1beta1"),
        ("grafanaserviceaccount", "GrafanaServiceAccount", "grafana.integreatly.org/v1beta1"),
        ("grafanasilence", "GrafanaSilence", "grafana.integreatly.org/v1beta1"),
        ("lokistack", "LokiStack", "loki.grafana.com/v1"),
        ("alertingrule", "AlertingRule", "loki.grafana.com/v1"),
        ("recordingrule", "RecordingRule", "loki.grafana.com/v1"),
        ("rulerconfig", "RulerConfig", "loki.grafana.com/v1"),
        ("opentelemetrycollector", "OpenTelemetryCollector", "opentelemetry.io/v1beta1"),
        ("targetallocator", "TargetAllocator", "opentelemetry.io/v1alpha1"),
        ("opampbridge", "OpAMPBridge", "opentelemetry.io/v1alpha1"),
        ("ciliumnetworkpolicy", "CiliumNetworkPolicy", "cilium.io/v2"),
        ("ciliumclusterwidenetworkpolicy", "CiliumClusterwideNetworkPolicy", "cilium.io/v2"),
        ("ciliumcidrgroup", "CiliumCIDRGroup", "cilium.io/v2"),
        ("ciliumlocalredirectpolicy", "CiliumLocalRedirectPolicy", "cilium.io/v2"),
        ("ciliumegressgatewaypolicy", "CiliumEgressGatewayPolicy", "cilium.io/v2"),
        ("ciliumloadbalancerippool", "CiliumLoadBalancerIPPool", "cilium.io/v2"),
        ("ciliumbgpadvertisement", "CiliumBGPAdvertisement", "cilium.io/v2"),
        ("ciliumbgpclusterconfig", "CiliumBGPClusterConfig", "cilium.io/v2"),
        ("ciliumbgppeerconfig", "CiliumBGPPeerConfig", "cilium.io/v2"),
        ("ciliumbgpnodeconfig", "CiliumBGPNodeConfig", "cilium.io/v2"),
        ("ciliumbgpnodeconfigoverride", "CiliumBGPNodeConfigOverride", "cilium.io/v2"),
        ("ciliumclusterwideenvoyconfig", "CiliumClusterwideEnvoyConfig", "cilium.io/v2"),
        ("ciliumenvoyconfig", "CiliumEnvoyConfig", "cilium.io/v2"),
        ("ciliumnodeconfig", "CiliumNodeConfig", "cilium.io/v2"),
    ] {
        let crd = load_crd(key).unwrap();
        assert_eq!(crd.kind, kind, "kind of {key}");
        assert_eq!(crd.api_version, api, "apiVersion of {key}");
    }

    // structural spot checks, one per ecosystem
    // Argo Rollouts: canary / blue-green strategies
    let crd = load_crd("rollout").unwrap();
    let strategy = child(child(&crd.root, "spec"), "strategy");
    let names: Vec<&str> = strategy
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"canary") && names.contains(&"blueGreen"));

    // Velero: a backup selects namespaces into a storage location
    let crd = load_crd("velerobackup").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"includedNamespaces"));
    assert!(names.contains(&"storageLocation"));

    // Rook Ceph: mons and storage define a cluster
    let crd = load_crd("cephcluster").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"mon") && names.contains(&"storage"));

    // Elastic: Elasticsearch node sets
    let crd = load_crd("elasticsearch").unwrap();
    let spec = child(&crd.root, "spec");
    assert!(matches!(child(spec, "nodeSets").kind, FieldKind::Array { .. }));

    // Grafana operator: dashboards carry their JSON
    let crd = load_crd("grafanadashboard").unwrap();
    assert!(matches!(
        child(child(&crd.root, "spec"), "json").kind,
        FieldKind::Str { .. }
    ));

    // Loki operator: storage and per-component templates
    let crd = load_crd("lokistack").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"storage") && names.contains(&"template"));

    // OpenTelemetry: the collector pipeline config is a structured object
    // (receivers, processors, exporters, …) in the stored v1beta1 version
    let crd = load_crd("opentelemetrycollector").unwrap();
    let config = child(child(&crd.root, "spec"), "config");
    let names: Vec<&str> = config
        .kind
        .object_children()
        .map(|c| c.iter().map(|d| d.name.as_str()).collect())
        .unwrap_or_default();
    assert!(
        names.contains(&"receivers") && names.contains(&"exporters"),
        "otel config children: {names:?}"
    );

    // Cilium: endpoint selector plus ingress/egress rule arrays
    let crd = load_crd("ciliumnetworkpolicy").unwrap();
    let spec = child(&crd.root, "spec");
    let names: Vec<&str> = spec
        .kind
        .object_children()
        .unwrap()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert!(names.contains(&"endpointSelector"));
    assert!(names.contains(&"ingress") && names.contains(&"egress"));
}
