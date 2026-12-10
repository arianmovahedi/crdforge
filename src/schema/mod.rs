//! Data model for a parsed CRD schema plus the registry of bundled CNPG CRDs.
//!
//! The bundled files are the published OpenAPI v3 schemas of the CloudNativePG
//! CRDs — the machine-readable source the online API reference is generated
//! from. Parsing them gives us every option for every directive together with
//! its documentation, type, allowed values, default and required flag.

pub mod parse;

use anyhow::Result;

/// The type of value a directive accepts.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Str {
        pattern: Option<String>,
    },
    Integer,
    Number,
    Boolean,
    /// `x-kubernetes-int-or-string` quantity (e.g. "10Gi" or "2")
    Quantity,
    Enum {
        values: Vec<String>,
    },
    /// object with `additionalProperties: <schema>` (e.g. labels, postgresql.parameters)
    Map {
        value: Box<FieldKind>,
    },
    Array {
        item: Box<FieldKind>,
        item_description: String,
    },
    Object {
        children: Vec<Directive>,
    },
    /// object with no declared properties — free-form YAML fragment
    FreeForm,
}

impl FieldKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            FieldKind::Str { .. } => "string",
            FieldKind::Integer => "integer",
            FieldKind::Number => "number",
            FieldKind::Boolean => "boolean",
            FieldKind::Quantity => "int-or-string",
            FieldKind::Enum { .. } => "string (enum)",
            FieldKind::Map { .. } => "map",
            FieldKind::Array { .. } => "array",
            FieldKind::Object { .. } => "object",
            FieldKind::FreeForm => "object (free-form)",
        }
    }

    pub fn object_children(&self) -> Option<&[Directive]> {
        match self {
            FieldKind::Object { children } => Some(children),
            _ => None,
        }
    }
}

/// One directive (a named field) from the CRD documentation.
#[derive(Debug, Clone, PartialEq)]
pub struct Directive {
    pub name: String,
    pub description: String,
    pub kind: FieldKind,
    /// default value as written in the documentation, if any (scalar defaults only)
    pub default: Option<String>,
    pub required: bool,
}

/// A parsed CRD.
pub struct Crd {
    pub key: &'static str,
    pub kind: String,
    pub api_version: String,
    pub description: String,
    /// synthetic root: children are `metadata` (hand-modelled) and `spec`
    pub root: Directive,
}

/// Registry entry for a bundled CRD schema.
pub struct Bundled {
    pub key: &'static str,
    pub label: &'static str,
    pub api_version: &'static str,
    pub blurb: &'static str,
    pub source: &'static str,
}

pub const BUNDLED: &[Bundled] = &[
    // ---- CloudNativePG ----
    Bundled {
        key: "cluster",
        label: "Cluster",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "Highly available PostgreSQL database cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_clusters.yaml"),
    },
    Bundled {
        key: "backup",
        label: "Backup",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "On-demand backup of a Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_backups.yaml"),
    },
    Bundled {
        key: "scheduledbackup",
        label: "ScheduledBackup",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "Scheduled (cron) recurring backups of a Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_scheduledbackups.yaml"),
    },
    Bundled {
        key: "pooler",
        label: "Pooler",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "PgBouncer connection pooler for a Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_poolers.yaml"),
    },
    Bundled {
        key: "imagecatalog",
        label: "ImageCatalog",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "Namespace-scoped catalog of PostgreSQL operand images",
        source: include_str!("../bundled/postgresql.cnpg.io_imagecatalogs.yaml"),
    },
    Bundled {
        key: "clusterimagecatalog",
        label: "ClusterImageCatalog",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "Cluster-wide catalog of PostgreSQL operand images",
        source: include_str!("../bundled/postgresql.cnpg.io_clusterimagecatalogs.yaml"),
    },
    Bundled {
        key: "database",
        label: "Database",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "PostgreSQL database managed by the Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_databases.yaml"),
    },
    Bundled {
        key: "databaserole",
        label: "DatabaseRole",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "PostgreSQL role managed by the Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_databaseroles.yaml"),
    },
    Bundled {
        key: "failoverquorum",
        label: "FailoverQuorum",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "Configuration for the failover quorum of a Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_failoverquorums.yaml"),
    },
    Bundled {
        key: "publication",
        label: "Publication",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "PostgreSQL publication managed by the Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_publications.yaml"),
    },
    Bundled {
        key: "subscription",
        label: "Subscription",
        api_version: "postgresql.cnpg.io/v1",
        blurb: "PostgreSQL subscription managed by the Cluster",
        source: include_str!("../bundled/postgresql.cnpg.io_subscriptions.yaml"),
    },
    // ---- HashiCorp Vault: bank-vaults operator ----
    Bundled {
        key: "vault",
        label: "Vault",
        api_version: "vault.banzaicloud.com/v1alpha1",
        blurb: "HashiCorp Vault cluster managed by the bank-vaults operator",
        source: include_str!("../bundled/vault.banzaicloud.com_vaults.yaml"),
    },
    // ---- HashiCorp Vault Secrets Operator (official) ----
    Bundled {
        key: "vaultconnection",
        label: "VaultConnection",
        api_version: "secrets.hashicorp.com/v1beta1",
        blurb: "Connection details for talking to a Vault server",
        source: include_str!("../bundled/secrets.hashicorp.com_vaultconnections.yaml"),
    },
    Bundled {
        key: "vaultauth",
        label: "VaultAuth",
        api_version: "secrets.hashicorp.com/v1beta1",
        blurb: "Authentication method for the Vault Secrets Operator",
        source: include_str!("../bundled/secrets.hashicorp.com_vaultauths.yaml"),
    },
    Bundled {
        key: "vaultstaticsecret",
        label: "VaultStaticSecret",
        api_version: "secrets.hashicorp.com/v1beta1",
        blurb: "Syncs a static secret from Vault into a Kubernetes secret",
        source: include_str!("../bundled/secrets.hashicorp.com_vaultstaticsecrets.yaml"),
    },
    Bundled {
        key: "vaultdynamicsecret",
        label: "VaultDynamicSecret",
        api_version: "secrets.hashicorp.com/v1beta1",
        blurb: "Syncs a dynamic secret lease from Vault into a Kubernetes secret",
        source: include_str!("../bundled/secrets.hashicorp.com_vaultdynamicsecrets.yaml"),
    },
    Bundled {
        key: "vaultpkisecret",
        label: "VaultPKISecret",
        api_version: "secrets.hashicorp.com/v1beta1",
        blurb: "Syncs a PKI certificate from Vault into a Kubernetes secret",
        source: include_str!("../bundled/secrets.hashicorp.com_vaultpkisecrets.yaml"),
    },
    // ---- Native Kubernetes objects (extracted from the published OpenAPI
    //      spec — see src/native.rs) ----
    Bundled {
        key: "pod",
        label: "Pod",
        api_version: "v1",
        blurb: "Smallest deployable unit: one or more containers sharing storage and network",
        source: include_str!("../bundled/native_pod.yaml"),
    },
    Bundled {
        key: "namespace",
        label: "Namespace",
        api_version: "v1",
        blurb: "Virtual cluster boundary scoping names and quotas",
        source: include_str!("../bundled/native_namespace.yaml"),
    },
    Bundled {
        key: "deployment",
        label: "Deployment",
        api_version: "apps/v1",
        blurb: "Rolling-managed set of identical pods",
        source: include_str!("../bundled/native_deployment.yaml"),
    },
    Bundled {
        key: "job",
        label: "Job",
        api_version: "batch/v1",
        blurb: "Runs pods to completion, retries until successful",
        source: include_str!("../bundled/native_job.yaml"),
    },
    Bundled {
        key: "cronjob",
        label: "CronJob",
        api_version: "batch/v1",
        blurb: "Runs Jobs on a cron schedule",
        source: include_str!("../bundled/native_cronjob.yaml"),
    },
    Bundled {
        key: "poddisruptionbudget",
        label: "PodDisruptionBudget",
        api_version: "policy/v1",
        blurb: "How many replicas may be down during voluntary disruptions",
        source: include_str!("../bundled/native_poddisruptionbudget.yaml"),
    },
    Bundled {
        key: "limitrange",
        label: "LimitRange",
        api_version: "v1",
        blurb: "Default/min/max resource constraints per object in a namespace",
        source: include_str!("../bundled/native_limitrange.yaml"),
    },
    Bundled {
        key: "configmap",
        label: "ConfigMap",
        api_version: "v1",
        blurb: "Non-confidential configuration data for pods to consume",
        source: include_str!("../bundled/native_configmap.yaml"),
    },
    Bundled {
        key: "secret",
        label: "Secret",
        api_version: "v1",
        blurb: "Sensitive data (base64) consumed by pods",
        source: include_str!("../bundled/native_secret.yaml"),
    },
    Bundled {
        key: "serviceaccount",
        label: "ServiceAccount",
        api_version: "v1",
        blurb: "Identity pods use when talking to the API server",
        source: include_str!("../bundled/native_serviceaccount.yaml"),
    },
    Bundled {
        key: "persistentvolume",
        label: "PersistentVolume",
        api_version: "v1",
        blurb: "Cluster-wide storage resource provisioned by an admin",
        source: include_str!("../bundled/native_persistentvolume.yaml"),
    },
    Bundled {
        key: "persistentvolumeclaim",
        label: "PersistentVolumeClaim",
        api_version: "v1",
        blurb: "A user's request for storage from a PersistentVolume",
        source: include_str!("../bundled/native_persistentvolumeclaim.yaml"),
    },
    Bundled {
        key: "role",
        label: "Role",
        api_version: "rbac.authorization.k8s.io/v1",
        blurb: "Namespaced RBAC permission rules",
        source: include_str!("../bundled/native_role.yaml"),
    },
    Bundled {
        key: "clusterrole",
        label: "ClusterRole",
        api_version: "rbac.authorization.k8s.io/v1",
        blurb: "Cluster-wide RBAC permission rules",
        source: include_str!("../bundled/native_clusterrole.yaml"),
    },
    Bundled {
        key: "rolebinding",
        label: "RoleBinding",
        api_version: "rbac.authorization.k8s.io/v1",
        blurb: "Grants a Role/ClusterRole to subjects in a namespace",
        source: include_str!("../bundled/native_rolebinding.yaml"),
    },
    Bundled {
        key: "clusterrolebinding",
        label: "ClusterRoleBinding",
        api_version: "rbac.authorization.k8s.io/v1",
        blurb: "Grants a ClusterRole cluster-wide to subjects",
        source: include_str!("../bundled/native_clusterrolebinding.yaml"),
    },
    Bundled {
        key: "ingress",
        label: "Ingress",
        api_version: "networking.k8s.io/v1",
        blurb: "HTTP(S) routing from outside the cluster to services",
        source: include_str!("../bundled/native_ingress.yaml"),
    },
    Bundled {
        key: "networkpolicy",
        label: "NetworkPolicy",
        api_version: "networking.k8s.io/v1",
        blurb: "Allowed network traffic flows for pods",
        source: include_str!("../bundled/native_networkpolicy.yaml"),
    },
    Bundled {
        key: "storageclass",
        label: "StorageClass",
        api_version: "storage.k8s.io/v1",
        blurb: "Parameters for dynamically provisioned PersistentVolumes",
        source: include_str!("../bundled/native_storageclass.yaml"),
    },
    Bundled {
        key: "mutatingwebhookconfiguration",
        label: "MutatingWebhookConfiguration",
        api_version: "admissionregistration.k8s.io/v1",
        blurb: "Registers mutating admission webhooks",
        source: include_str!("../bundled/native_mutatingwebhookconfiguration.yaml"),
    },
    Bundled {
        key: "validatingwebhookconfiguration",
        label: "ValidatingWebhookConfiguration",
        api_version: "admissionregistration.k8s.io/v1",
        blurb: "Registers validating admission webhooks",
        source: include_str!("../bundled/native_validatingwebhookconfiguration.yaml"),
    },
    Bundled {
        key: "validatingadmissionpolicy",
        label: "ValidatingAdmissionPolicy",
        api_version: "admissionregistration.k8s.io/v1",
        blurb: "Cluster-wide in-tree policy: CEL validations on admission requests",
        source: include_str!("../bundled/native_validatingadmissionpolicy.yaml"),
    },
    // ---- Gateway API (Kubernetes SIG CRDs) ----
    Bundled {
        key: "gatewayclass",
        label: "GatewayClass",
        api_version: "gateway.networking.k8s.io/v1",
        blurb: "The class of controller implementing a Gateway",
        source: include_str!("../bundled/gateway.networking.k8s.io_gatewayclasses.yaml"),
    },
    Bundled {
        key: "gateway",
        label: "Gateway",
        api_version: "gateway.networking.k8s.io/v1",
        blurb: "An instance of a traffic-routing infrastructure",
        source: include_str!("../bundled/gateway.networking.k8s.io_gateways.yaml"),
    },
    Bundled {
        key: "httproute",
        label: "HTTPRoute",
        api_version: "gateway.networking.k8s.io/v1",
        blurb: "HTTP request routing rules for a Gateway",
        source: include_str!("../bundled/gateway.networking.k8s.io_httproutes.yaml"),
    },
    Bundled {
        key: "grpcroute",
        label: "GRPCRoute",
        api_version: "gateway.networking.k8s.io/v1",
        blurb: "gRPC request routing rules for a Gateway",
        source: include_str!("../bundled/gateway.networking.k8s.io_grpcroutes.yaml"),
    },
    Bundled {
        key: "referencegrant",
        label: "ReferenceGrant",
        api_version: "gateway.networking.k8s.io/v1beta1",
        blurb: "Allows cross-namespace references between Gateway API resources",
        source: include_str!("../bundled/gateway.networking.k8s.io_referencegrants.yaml"),
    },
    // ---- Capsule (multi-tenant Kubernetes operator) ----
    Bundled {
        key: "tenant",
        label: "Tenant",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "An isolated tenant: namespaces, quotas, RBAC and policies",
        source: include_str!("../bundled/capsule.clastix.io_tenants.yaml"),
    },
    Bundled {
        key: "capsuleconfiguration",
        label: "CapsuleConfiguration",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Global operator configuration for Capsule",
        source: include_str!("../bundled/capsule.clastix.io_capsuleconfigurations.yaml"),
    },
    Bundled {
        key: "tenantresource",
        label: "TenantResource",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Propagates a resource into every namespace of a Tenant",
        source: include_str!("../bundled/capsule.clastix.io_tenantresources.yaml"),
    },
    Bundled {
        key: "globaltenantresource",
        label: "GlobalTenantResource",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Propagates a resource into all Tenants cluster-wide",
        source: include_str!("../bundled/capsule.clastix.io_globaltenantresources.yaml"),
    },
    Bundled {
        key: "customquota",
        label: "CustomQuota",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Extends Tenant quotas with operator-specific limits",
        source: include_str!("../bundled/capsule.clastix.io_customquotas.yaml"),
    },
    Bundled {
        key: "globalcustomquota",
        label: "GlobalCustomQuota",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Cluster-wide defaults for operator-specific Tenant limits",
        source: include_str!("../bundled/capsule.clastix.io_globalcustomquotas.yaml"),
    },
    Bundled {
        key: "resourcepool",
        label: "ResourcePool",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Shared pool of resources allocated across Tenants",
        source: include_str!("../bundled/capsule.clastix.io_resourcepools.yaml"),
    },
    Bundled {
        key: "resourcepoolclaim",
        label: "ResourcePoolClaim",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "A Tenant's claim on a ResourcePool",
        source: include_str!("../bundled/capsule.clastix.io_resourcepoolclaims.yaml"),
    },
    Bundled {
        key: "quantityledger",
        label: "QuantityLedger",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Bookkeeping of resource usage against ResourcePools",
        source: include_str!("../bundled/capsule.clastix.io_quantityledgers.yaml"),
    },
    Bundled {
        key: "globalresourcequota",
        label: "GlobalResourceQuota",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Cluster-wide defaults for Tenant resource quotas",
        source: include_str!("../bundled/capsule.clastix.io_globalresourcequotas.yaml"),
    },
    Bundled {
        key: "tenantowner",
        label: "TenantOwner",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Marks a user or group as owner of a Tenant",
        source: include_str!("../bundled/capsule.clastix.io_tenantowners.yaml"),
    },
    Bundled {
        key: "rulestatuses",
        label: "RuleStatus",
        api_version: "capsule.clastix.io/v1beta2",
        blurb: "Status of enforced rules, for auditing tenant compliance",
        source: include_str!("../bundled/capsule.clastix.io_rulestatuses.yaml"),
    },
    // ---- KEDA (Kubernetes Event-driven Autoscaler) ----
    Bundled {
        key: "scaledobject",
        label: "ScaledObject",
        api_version: "keda.sh/v1alpha1",
        blurb: "Auto-scaling rules for a Deployment or StatefulSet driven by event sources",
        source: include_str!("../bundled/keda.sh_scaledobjects.yaml"),
    },
    Bundled {
        key: "scaledjob",
        label: "ScaledJob",
        api_version: "keda.sh/v1alpha1",
        blurb: "Runs Jobs driven by event sources (queue-based batch workloads)",
        source: include_str!("../bundled/keda.sh_scaledjobs.yaml"),
    },
    Bundled {
        key: "triggerauthentication",
        label: "TriggerAuthentication",
        api_version: "keda.sh/v1alpha1",
        blurb: "Credentials and secrets for a scaler's event source (namespace-scoped)",
        source: include_str!("../bundled/keda.sh_triggerauthentications.yaml"),
    },
    Bundled {
        key: "clustertriggerauthentication",
        label: "ClusterTriggerAuthentication",
        api_version: "keda.sh/v1alpha1",
        blurb: "Cluster-wide credentials for a scaler's event source",
        source: include_str!("../bundled/keda.sh_clustertriggerauthentications.yaml"),
    },
    Bundled {
        key: "cloudeventsource",
        label: "CloudEventSource",
        api_version: "eventing.keda.sh/v1alpha1",
        blurb: "Publishes KEDA scaling events as CloudEvents to a destination",
        source: include_str!("../bundled/eventing.keda.sh_cloudeventsources.yaml"),
    },
    Bundled {
        key: "clustercloudeventsource",
        label: "ClusterCloudEventSource",
        api_version: "eventing.keda.sh/v1alpha1",
        blurb: "Cluster-wide CloudEvents destination for KEDA scaling events",
        source: include_str!("../bundled/eventing.keda.sh_clustercloudeventsources.yaml"),
    },
    // ---- cert-manager ----
    Bundled {
        key: "certificate",
        label: "Certificate",
        api_version: "cert-manager.io/v1",
        blurb: "Requests and renews an X.509 certificate from an Issuer",
        source: include_str!("../bundled/cert-manager.io_certificates.yaml"),
    },
    Bundled {
        key: "issuer",
        label: "Issuer",
        api_version: "cert-manager.io/v1",
        blurb: "A namespace-scoped X.509 issuer (CA, ACME, self-signed, …)",
        source: include_str!("../bundled/cert-manager.io_issuers.yaml"),
    },
    Bundled {
        key: "clusterissuer",
        label: "ClusterIssuer",
        api_version: "cert-manager.io/v1",
        blurb: "A cluster-wide X.509 issuer (CA, ACME, self-signed, …)",
        source: include_str!("../bundled/cert-manager.io_clusterissuers.yaml"),
    },
    Bundled {
        key: "certificaterequest",
        label: "CertificateRequest",
        api_version: "cert-manager.io/v1",
        blurb: "The resource sent to an Issuer to obtain a signed certificate",
        source: include_str!("../bundled/cert-manager.io_certificaterequests.yaml"),
    },
    Bundled {
        key: "challenge",
        label: "Challenge",
        api_version: "acme.cert-manager.io/v1",
        blurb: "Resolves an ACME challenge authorization for a domain",
        source: include_str!("../bundled/acme.cert-manager.io_challenges.yaml"),
    },
    Bundled {
        key: "order",
        label: "Order",
        api_version: "acme.cert-manager.io/v1",
        blurb: "Tracks an ACME order and its challenges for a certificate",
        source: include_str!("../bundled/acme.cert-manager.io_orders.yaml"),
    },
];

/// Section of the startup menu a resource belongs to, derived from its
/// apiVersion — each ecosystem is a separate page of the drill-down menu.
pub fn section(api_version: &str) -> &'static str {
    if api_version.contains("cnpg") {
        "CloudNativePG"
    } else if api_version.contains("vault") || api_version.contains("hashicorp") {
        "HashiCorp Vault"
    } else if api_version.contains("gateway.networking") {
        "Gateway API"
    } else if api_version.contains("capsule") {
        "Capsule (multi-tenant Kubernetes)"
    } else if api_version.contains("keda") {
        "KEDA (event-driven autoscaler)"
    } else if api_version.contains("cert-manager") {
        "cert-manager"
    } else {
        "Native Kubernetes"
    }
}

/// The drill-down menu: each ecosystem in registry order with the indices of
/// its bundled kinds.
pub fn sections() -> Vec<(&'static str, Vec<usize>)> {
    let mut out: Vec<(&'static str, Vec<usize>)> = Vec::new();
    for (i, b) in BUNDLED.iter().enumerate() {
        let s = section(b.api_version);
        match out.iter_mut().find(|(name, _)| *name == s) {
            Some((_, items)) => items.push(i),
            None => out.push((s, vec![i])),
        }
    }
    out
}

pub fn load_crd(key: &str) -> Result<Crd> {
    let b = BUNDLED
        .iter()
        .find(|b| b.key == key)
        .ok_or_else(|| anyhow::anyhow!("unknown CRD: {key}"))?;
    parse::parse_crd(b.key, b.source)
}
