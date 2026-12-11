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
    // ---- ArgoCD ----
    Bundled {
        key: "application",
        label: "Application",
        api_version: "argoproj.io/v1alpha1",
        blurb: "GitOps deployment of an app from a source repo into a destination",
        source: include_str!("../bundled/argoproj.io_applications.yaml"),
    },
    Bundled {
        key: "applicationset",
        label: "ApplicationSet",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Template generating Applications across a matrix of parameters",
        source: include_str!("../bundled/argoproj.io_applicationsets.yaml"),
    },
    Bundled {
        key: "appproject",
        label: "AppProject",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Logical grouping of Applications: repos, clusters and RBAC",
        source: include_str!("../bundled/argoproj.io_appprojects.yaml"),
    },
    Bundled {
        key: "argocd",
        label: "ArgoCD",
        api_version: "argoproj.io/v1beta1",
        blurb: "Argo CD server installation managed by the argocd-operator",
        source: include_str!("../bundled/argoproj.io_argocds.yaml"),
    },
    Bundled {
        key: "argocdexport",
        label: "ArgoCDExport",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Backup export of an ArgoCD custom resource",
        source: include_str!("../bundled/argoproj.io_argocdexports.yaml"),
    },
    Bundled {
        key: "namespacemanagement",
        label: "NamespaceManagement",
        api_version: "argoproj.io/v1beta1",
        blurb: "Operator-managed namespace for an Application destination",
        source: include_str!("../bundled/argoproj.io_namespacemanagements.yaml"),
    },
    Bundled {
        key: "argocdnotification",
        label: "NotificationsConfiguration",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Notification templates and triggers for the notifications controller",
        source: include_str!("../bundled/argoproj.io_notificationsconfigurations.yaml"),
    },
    Bundled {
        key: "argocdimageupdater",
        label: "ImageUpdater",
        api_version: "argocd-image-updater.argoproj.io/v1alpha1",
        blurb: "Argo CD image-updater controller configuration",
        source: include_str!("../bundled/argocd-image-updater.argoproj.io_imageupdaters.yaml"),
    },
    // ---- Argo Rollouts ----
    Bundled {
        key: "rollout",
        label: "Rollout",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Progressive delivery: canary or blue-green replacement for a Deployment",
        source: include_str!("../bundled/argoproj.io_rollouts.yaml"),
    },
    Bundled {
        key: "analysisrun",
        label: "AnalysisRun",
        api_version: "argoproj.io/v1alpha1",
        blurb: "One execution of an AnalysisTemplate's metric queries",
        source: include_str!("../bundled/argoproj.io_analysisruns.yaml"),
    },
    Bundled {
        key: "analysistemplate",
        label: "AnalysisTemplate",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Reusable metric queries that gate a rollout",
        source: include_str!("../bundled/argoproj.io_analysistemplates.yaml"),
    },
    Bundled {
        key: "clusteranalysistemplate",
        label: "ClusterAnalysisTemplate",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Cluster-wide reusable metric queries for rollouts",
        source: include_str!("../bundled/argoproj.io_clusteranalysistemplates.yaml"),
    },
    Bundled {
        key: "experiment",
        label: "Experiment",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Runs template replicas for a limited time (A/B testing steps)",
        source: include_str!("../bundled/argoproj.io_experiments.yaml"),
    },
    Bundled {
        key: "rolloutplugin",
        label: "RolloutPlugin",
        api_version: "argoproj.io/v1alpha1",
        blurb: "Traffic-routing plugin script referenced by a Rollout",
        source: include_str!("../bundled/argoproj.io_rolloutplugins.yaml"),
    },
    // ---- Kyverno: policy kinds (kyverno.io) ----
    Bundled {
        key: "clusterpolicy",
        label: "ClusterPolicy",
        api_version: "kyverno.io/v1",
        blurb: "Cluster-wide validating/mutating/generating policy rule set",
        source: include_str!("../bundled/kyverno.io_clusterpolicies.yaml"),
    },
    Bundled {
        key: "policy",
        label: "Policy",
        api_version: "kyverno.io/v1",
        blurb: "Namespaced validating/mutating/generating policy rule set",
        source: include_str!("../bundled/kyverno.io_policies.yaml"),
    },
    Bundled {
        key: "cleanuppolicy",
        label: "CleanupPolicy",
        api_version: "kyverno.io/v2",
        blurb: "Namespaced scheduled deletion of matching resources",
        source: include_str!("../bundled/kyverno.io_cleanuppolicies.yaml"),
    },
    Bundled {
        key: "clustercleanuppolicy",
        label: "ClusterCleanupPolicy",
        api_version: "kyverno.io/v2",
        blurb: "Cluster-wide scheduled deletion of matching resources",
        source: include_str!("../bundled/kyverno.io_clustercleanuppolicies.yaml"),
    },
    Bundled {
        key: "policyexception",
        label: "PolicyException",
        api_version: "kyverno.io/v2",
        blurb: "Exempts matching resources from named policies",
        source: include_str!("../bundled/kyverno.io_policyexceptions.yaml"),
    },
    Bundled {
        key: "globalcontextentry",
        label: "GlobalContextEntry",
        api_version: "kyverno.io/v2beta1",
        blurb: "Cluster-wide external data (API call or image registry) for rules",
        source: include_str!("../bundled/kyverno.io_globalcontextentries.yaml"),
    },
    Bundled {
        key: "updaterequest",
        label: "UpdateRequest",
        api_version: "kyverno.io/v2",
        blurb: "Internal object tracking generate/mutate rule application",
        source: include_str!("../bundled/kyverno.io_updaterequests.yaml"),
    },
    // ---- Kyverno: the CEL declarative policy API (policies.kyverno.io) ----
    Bundled {
        key: "validatingpolicy",
        label: "ValidatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "CEL validating admission rule (declarative policy API)",
        source: include_str!("../bundled/policies.kyverno.io_validatingpolicies.yaml"),
    },
    Bundled {
        key: "namespacedvalidatingpolicy",
        label: "NamespacedValidatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Namespaced CEL validating admission rule",
        source: include_str!("../bundled/policies.kyverno.io_namespacedvalidatingpolicies.yaml"),
    },
    Bundled {
        key: "mutatingpolicy",
        label: "MutatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "CEL mutating admission rule (declarative policy API)",
        source: include_str!("../bundled/policies.kyverno.io_mutatingpolicies.yaml"),
    },
    Bundled {
        key: "namespacedmutatingpolicy",
        label: "NamespacedMutatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Namespaced CEL mutating admission rule",
        source: include_str!("../bundled/policies.kyverno.io_namespacedmutatingpolicies.yaml"),
    },
    Bundled {
        key: "generatingpolicy",
        label: "GeneratingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "CEL rule that generates companion resources",
        source: include_str!("../bundled/policies.kyverno.io_generatingpolicies.yaml"),
    },
    Bundled {
        key: "namespacedgeneratingpolicy",
        label: "NamespacedGeneratingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Namespaced CEL rule that generates companion resources",
        source: include_str!("../bundled/policies.kyverno.io_namespacedgeneratingpolicies.yaml"),
    },
    Bundled {
        key: "deletingpolicy",
        label: "DeletingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "CEL rule that deletes matching resources",
        source: include_str!("../bundled/policies.kyverno.io_deletingpolicies.yaml"),
    },
    Bundled {
        key: "namespaceddeletingpolicy",
        label: "NamespacedDeletingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Namespaced CEL rule that deletes matching resources",
        source: include_str!("../bundled/policies.kyverno.io_namespaceddeletingpolicies.yaml"),
    },
    Bundled {
        key: "imagevalidatingpolicy",
        label: "ImageValidatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "CEL rule verifying container images (attestations, signatures)",
        source: include_str!("../bundled/policies.kyverno.io_imagevalidatingpolicies.yaml"),
    },
    Bundled {
        key: "namespacedimagevalidatingpolicy",
        label: "NamespacedImageValidatingPolicy",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Namespaced CEL rule verifying container images",
        source: include_str!("../bundled/policies.kyverno.io_namespacedimagevalidatingpolicies.yaml"),
    },
    Bundled {
        key: "policyexceptionbeta",
        label: "PolicyException",
        api_version: "policies.kyverno.io/v1beta1",
        blurb: "Exempts resources from policies (declarative policy API)",
        source: include_str!("../bundled/policies.kyverno.io_policyexceptions.yaml"),
    },
    // ---- Kyverno: report objects (written by the engine) ----
    Bundled {
        key: "policyreport",
        label: "PolicyReport",
        api_version: "wgpolicyk8s.io/v1alpha2",
        blurb: "Per-namespace policy compliance results (wgpolicyk8s.io)",
        source: include_str!("../bundled/wgpolicyk8s.io_policyreports.yaml"),
    },
    Bundled {
        key: "clusterpolicyreport",
        label: "ClusterPolicyReport",
        api_version: "wgpolicyk8s.io/v1alpha2",
        blurb: "Cluster-wide policy compliance results (wgpolicyk8s.io)",
        source: include_str!("../bundled/wgpolicyk8s.io_clusterpolicyreports.yaml"),
    },
    Bundled {
        key: "ephemeralreport",
        label: "EphemeralReport",
        api_version: "reports.kyverno.io/v1",
        blurb: "Short-lived results of one policy evaluation",
        source: include_str!("../bundled/reports.kyverno.io_ephemeralreports.yaml"),
    },
    Bundled {
        key: "clusterephemeralreport",
        label: "ClusterEphemeralReport",
        api_version: "reports.kyverno.io/v1",
        blurb: "Cluster-wide short-lived results of one policy evaluation",
        source: include_str!("../bundled/reports.kyverno.io_clusterephemeralreports.yaml"),
    },
    // ---- Native Kubernetes: further core/config kinds ----
    Bundled {
        key: "resourcequota",
        label: "ResourceQuota",
        api_version: "v1",
        blurb: "Hard limits on aggregate resource consumption per namespace",
        source: include_str!("../bundled/native_resourcequota.yaml"),
    },
    Bundled {
        key: "priorityclass",
        label: "PriorityClass",
        api_version: "scheduling.k8s.io/v1",
        blurb: "Maps a priority value to a class name for pod scheduling",
        source: include_str!("../bundled/native_priorityclass.yaml"),
    },
    Bundled {
        key: "ingressclass",
        label: "IngressClass",
        api_version: "networking.k8s.io/v1",
        blurb: "The class of controller implementing an Ingress",
        source: include_str!("../bundled/native_ingressclass.yaml"),
    },
    Bundled {
        key: "runtimeclass",
        label: "RuntimeClass",
        api_version: "node.k8s.io/v1",
        blurb: "Selects the container runtime configuration for a pod",
        source: include_str!("../bundled/native_runtimeclass.yaml"),
    },
    Bundled {
        key: "service",
        label: "Service",
        api_version: "v1",
        blurb: "Stable virtual IP/DNS exposing a set of pods",
        source: include_str!("../bundled/native_service.yaml"),
    },
    Bundled {
        key: "endpoints",
        label: "Endpoints",
        api_version: "v1",
        blurb: "Legacy addresses backing a Service (superseded by EndpointSlice)",
        source: include_str!("../bundled/native_endpoints.yaml"),
    },
    Bundled {
        key: "endpointslice",
        label: "EndpointSlice",
        api_version: "discovery.k8s.io/v1",
        blurb: "Scalable list of network endpoints backing a Service",
        source: include_str!("../bundled/native_endpointslice.yaml"),
    },
    Bundled {
        key: "lease",
        label: "Lease",
        api_version: "coordination.k8s.io/v1",
        blurb: "Heartbeat/lock object for leader election and node lifecycle",
        source: include_str!("../bundled/native_lease.yaml"),
    },
    Bundled {
        key: "apiservice",
        label: "APIService",
        api_version: "apiregistration.k8s.io/v1",
        blurb: "Registers an aggregated API server under a group/version",
        source: include_str!("../bundled/native_apiservice.yaml"),
    },
    Bundled {
        key: "csidriver",
        label: "CSIDriver",
        api_version: "storage.k8s.io/v1",
        blurb: "Cluster-wide registration of a CSI driver and its capabilities",
        source: include_str!("../bundled/native_csidriver.yaml"),
    },
    Bundled {
        key: "csinode",
        label: "CSINode",
        api_version: "storage.k8s.io/v1",
        blurb: "Per-node CSI driver topology information",
        source: include_str!("../bundled/native_csinode.yaml"),
    },
    Bundled {
        key: "volumeattachment",
        label: "VolumeAttachment",
        api_version: "storage.k8s.io/v1",
        blurb: "Attaches a volume to a node via a CSI driver",
        source: include_str!("../bundled/native_volumeattachment.yaml"),
    },
    Bundled {
        key: "horizontalpodautoscaler",
        label: "HorizontalPodAutoscaler",
        api_version: "autoscaling/v2",
        blurb: "Automatically scales a workload from observed metrics",
        source: include_str!("../bundled/native_horizontalpodautoscaler.yaml"),
    },
    // ---- Native Kubernetes: newer families (DRA, storage migration, alpha
    //      admission policies) ----
    Bundled {
        key: "resourceclaim",
        label: "ResourceClaim",
        api_version: "resource.k8s.io/v1beta1",
        blurb: "A workload's request for devices from a driver-allocated pool (DRA)",
        source: include_str!("../bundled/native_resourceclaim.yaml"),
    },
    Bundled {
        key: "resourceclaimtemplate",
        label: "ResourceClaimTemplate",
        api_version: "resource.k8s.io/v1beta1",
        blurb: "Template for creating ResourceClaims alongside pods (DRA)",
        source: include_str!("../bundled/native_resourceclaimtemplate.yaml"),
    },
    Bundled {
        key: "resourceslice",
        label: "ResourceSlice",
        api_version: "resource.k8s.io/v1beta1",
        blurb: "A driver's published inventory of allocatable devices (DRA)",
        source: include_str!("../bundled/native_resourceslice.yaml"),
    },
    Bundled {
        key: "deviceclass",
        label: "DeviceClass",
        api_version: "resource.k8s.io/v1beta1",
        blurb: "Vendor-specific selectors and config for a class of devices (DRA)",
        source: include_str!("../bundled/native_deviceclass.yaml"),
    },
    Bundled {
        key: "storageversionmigration",
        label: "StorageVersionMigration",
        api_version: "storagemigration.k8s.io/v1alpha1",
        blurb: "Requests migration of stored objects to the latest storage version",
        source: include_str!("../bundled/native_storageversionmigration.yaml"),
    },
    Bundled {
        key: "mutatingadmissionpolicy",
        label: "MutatingAdmissionPolicy",
        api_version: "admissionregistration.k8s.io/v1alpha1",
        blurb: "Cluster-wide in-tree policy: CEL mutations on admission requests",
        source: include_str!("../bundled/native_mutatingadmissionpolicy.yaml"),
    },
    Bundled {
        key: "mutatingadmissionpolicybinding",
        label: "MutatingAdmissionPolicyBinding",
        api_version: "admissionregistration.k8s.io/v1alpha1",
        blurb: "Binds a MutatingAdmissionPolicy to matched resources with params",
        source: include_str!("../bundled/native_mutatingadmissionpolicybinding.yaml"),
    },
    // ---- Prometheus Operator ----
    Bundled {
        key: "prometheus",
        label: "Prometheus",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Runs a highly available Prometheus server with its scrapes",
        source: include_str!("../bundled/monitoring.coreos.com_prometheuses.yaml"),
    },
    Bundled {
        key: "alertmanager",
        label: "Alertmanager",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Runs a highly available Alertmanager cluster for alert routing",
        source: include_str!("../bundled/monitoring.coreos.com_alertmanagers.yaml"),
    },
    Bundled {
        key: "prometheusrule",
        label: "PrometheusRule",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Alerting and recording rules for Prometheus",
        source: include_str!("../bundled/monitoring.coreos.com_prometheusrules.yaml"),
    },
    Bundled {
        key: "servicemonitor",
        label: "ServiceMonitor",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Scrapes Services matching label selectors for Prometheus",
        source: include_str!("../bundled/monitoring.coreos.com_servicemonitors.yaml"),
    },
    Bundled {
        key: "podmonitor",
        label: "PodMonitor",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Scrapes pods matching label selectors for Prometheus",
        source: include_str!("../bundled/monitoring.coreos.com_podmonitors.yaml"),
    },
    Bundled {
        key: "probe",
        label: "Probe",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Blackbox probes of static targets through the exporter",
        source: include_str!("../bundled/monitoring.coreos.com_probes.yaml"),
    },
    Bundled {
        key: "thanosruler",
        label: "ThanosRuler",
        api_version: "monitoring.coreos.com/v1",
        blurb: "Runs a Thanos Ruler evaluating recording and alerting rules",
        source: include_str!("../bundled/monitoring.coreos.com_thanosrulers.yaml"),
    },
    Bundled {
        key: "scrapeconfig",
        label: "ScrapeConfig",
        api_version: "monitoring.coreos.com/v1alpha1",
        blurb: "Extra scrape_config entries for a Prometheus",
        source: include_str!("../bundled/monitoring.coreos.com_scrapeconfigs.yaml"),
    },
    Bundled {
        key: "prometheusagent",
        label: "PrometheusAgent",
        api_version: "monitoring.coreos.com/v1alpha1",
        blurb: "Agent-mode Prometheus: remote-write only, no local storage",
        source: include_str!("../bundled/monitoring.coreos.com_prometheusagents.yaml"),
    },
    Bundled {
        key: "alertmanagerconfig",
        label: "AlertmanagerConfig",
        api_version: "monitoring.coreos.com/v1alpha1",
        blurb: "Namespaced alert routing rules merged into an Alertmanager",
        source: include_str!("../bundled/monitoring.coreos.com_alertmanagerconfigs.yaml"),
    },
    // ---- Jaeger ----
    Bundled {
        key: "jaeger",
        label: "Jaeger",
        api_version: "jaegertracing.io/v1",
        blurb: "Jaeger tracing deployment (allInOne, production or sidecar)",
        source: include_str!("../bundled/jaegertracing.io_jaegers.yaml"),
    },
    // ---- Velero ----
    Bundled {
        key: "velerobackup",
        label: "Backup",
        api_version: "velero.io/v1",
        blurb: "Point-in-time backup of the selected Kubernetes resources",
        source: include_str!("../bundled/velero.io_backups.yaml"),
    },
    Bundled {
        key: "restore",
        label: "Restore",
        api_version: "velero.io/v1",
        blurb: "Restores backed-up resources into the cluster",
        source: include_str!("../bundled/velero.io_restores.yaml"),
    },
    Bundled {
        key: "schedule",
        label: "Schedule",
        api_version: "velero.io/v1",
        blurb: "Cron schedule creating recurring Backups",
        source: include_str!("../bundled/velero.io_schedules.yaml"),
    },
    Bundled {
        key: "backupstoragelocation",
        label: "BackupStorageLocation",
        api_version: "velero.io/v1",
        blurb: "Where backups and snapshots are persisted (S3, Azure, GCP…)",
        source: include_str!("../bundled/velero.io_backupstoragelocations.yaml"),
    },
    Bundled {
        key: "volumesnapshotlocation",
        label: "VolumeSnapshotLocation",
        api_version: "velero.io/v1",
        blurb: "Where volume snapshots are created",
        source: include_str!("../bundled/velero.io_volumesnapshotlocations.yaml"),
    },
    Bundled {
        key: "backuprepository",
        label: "BackupRepository",
        api_version: "velero.io/v1",
        blurb: "Storage repository for pod volume backups",
        source: include_str!("../bundled/velero.io_backuprepositories.yaml"),
    },
    Bundled {
        key: "deletebackuprequest",
        label: "DeleteBackupRequest",
        api_version: "velero.io/v1",
        blurb: "Requests deletion of a backup and its snapshots",
        source: include_str!("../bundled/velero.io_deletebackuprequests.yaml"),
    },
    Bundled {
        key: "downloadrequest",
        label: "DownloadRequest",
        api_version: "velero.io/v1",
        blurb: "Requests a downloadable backup artifact URL",
        source: include_str!("../bundled/velero.io_downloadrequests.yaml"),
    },
    Bundled {
        key: "podvolumebackup",
        label: "PodVolumeBackup",
        api_version: "velero.io/v1",
        blurb: "Backs up a pod volume into the backup repository",
        source: include_str!("../bundled/velero.io_podvolumebackups.yaml"),
    },
    Bundled {
        key: "podvolumerestore",
        label: "PodVolumeRestore",
        api_version: "velero.io/v1",
        blurb: "Restores a pod volume from the backup repository",
        source: include_str!("../bundled/velero.io_podvolumerestores.yaml"),
    },
    Bundled {
        key: "serverstatusrequest",
        label: "ServerStatusRequest",
        api_version: "velero.io/v1",
        blurb: "Probes the Velero server for its plugin status",
        source: include_str!("../bundled/velero.io_serverstatusrequests.yaml"),
    },
    Bundled {
        key: "dataupload",
        label: "DataUpload",
        api_version: "velero.io/v2alpha1",
        blurb: "Internal request moving backup data to a repository",
        source: include_str!("../bundled/velero.io_datauploads.yaml"),
    },
    Bundled {
        key: "datadownload",
        label: "DataDownload",
        api_version: "velero.io/v2alpha1",
        blurb: "Internal request moving restore data from a repository",
        source: include_str!("../bundled/velero.io_datadownloads.yaml"),
    },
    // ---- Rook Ceph ----
    Bundled {
        key: "cephcluster",
        label: "CephCluster",
        api_version: "ceph.rook.io/v1",
        blurb: "A Ceph cluster: mons, mgrs, OSDs and its storage",
        source: include_str!("../bundled/ceph.rook.io_cephclusters.yaml"),
    },
    Bundled {
        key: "cephblockpool",
        label: "CephBlockPool",
        api_version: "ceph.rook.io/v1",
        blurb: "Replicated or erasure-coded Ceph RBD pool",
        source: include_str!("../bundled/ceph.rook.io_cephblockpools.yaml"),
    },
    Bundled {
        key: "cephblockpoolradosnamespace",
        label: "CephBlockPoolRadosNamespace",
        api_version: "ceph.rook.io/v1",
        blurb: "Rados namespace slice of a CephBlockPool",
        source: include_str!("../bundled/ceph.rook.io_cephblockpoolradosnamespaces.yaml"),
    },
    Bundled {
        key: "cephfilesystem",
        label: "CephFilesystem",
        api_version: "ceph.rook.io/v1",
        blurb: "CephFS file system with its data and metadata pools",
        source: include_str!("../bundled/ceph.rook.io_cephfilesystems.yaml"),
    },
    Bundled {
        key: "cephfilesystemmirror",
        label: "CephFilesystemMirror",
        api_version: "ceph.rook.io/v1",
        blurb: "Mirrors a CephFS to a remote Ceph cluster",
        source: include_str!("../bundled/ceph.rook.io_cephfilesystemmirrors.yaml"),
    },
    Bundled {
        key: "cephfilesystemsubvolumegroup",
        label: "CephFilesystemSubVolumeGroup",
        api_version: "ceph.rook.io/v1",
        blurb: "SubVolume group of a CephFS file system",
        source: include_str!("../bundled/ceph.rook.io_cephfilesystemsubvolumegroups.yaml"),
    },
    Bundled {
        key: "cephnfs",
        label: "CephNFS",
        api_version: "ceph.rook.io/v1",
        blurb: "NFS-Ganesha server exporting CephFS volumes",
        source: include_str!("../bundled/ceph.rook.io_cephnfses.yaml"),
    },
    Bundled {
        key: "cephnvmeofgateway",
        label: "CephNVMeOFGateway",
        api_version: "ceph.rook.io/v1",
        blurb: "NVMe-oF gateway onto a Ceph RBD pool",
        source: include_str!("../bundled/ceph.rook.io_cephnvmeofgateways.yaml"),
    },
    Bundled {
        key: "cephobjectstore",
        label: "CephObjectStore",
        api_version: "ceph.rook.io/v1",
        blurb: "Ceph RGW object store with its pools",
        source: include_str!("../bundled/ceph.rook.io_cephobjectstores.yaml"),
    },
    Bundled {
        key: "cephobjectstoreuser",
        label: "CephObjectStoreUser",
        api_version: "ceph.rook.io/v1",
        blurb: "RGW user credentials for a CephObjectStore",
        source: include_str!("../bundled/ceph.rook.io_cephobjectstoreusers.yaml"),
    },
    Bundled {
        key: "cephobjectstoreaccount",
        label: "CephObjectStoreAccount",
        api_version: "ceph.rook.io/v1",
        blurb: "RGW account bound to a CephObjectStore user",
        source: include_str!("../bundled/ceph.rook.io_cephobjectstoreaccounts.yaml"),
    },
    Bundled {
        key: "cephobjectzone",
        label: "CephObjectZone",
        api_version: "ceph.rook.io/v1",
        blurb: "Zone of a multisite Ceph object store",
        source: include_str!("../bundled/ceph.rook.io_cephobjectzones.yaml"),
    },
    Bundled {
        key: "cephobjectzonegroup",
        label: "CephObjectZoneGroup",
        api_version: "ceph.rook.io/v1",
        blurb: "Zone group of a multisite Ceph object store",
        source: include_str!("../bundled/ceph.rook.io_cephobjectzonegroups.yaml"),
    },
    Bundled {
        key: "cephobjectrealm",
        label: "CephObjectRealm",
        api_version: "ceph.rook.io/v1",
        blurb: "Realm of a multisite Ceph object store",
        source: include_str!("../bundled/ceph.rook.io_cephobjectrealms.yaml"),
    },
    Bundled {
        key: "cephrbdmirror",
        label: "CephRBDMirror",
        api_version: "ceph.rook.io/v1",
        blurb: "Mirrors RBD images to a remote Ceph cluster",
        source: include_str!("../bundled/ceph.rook.io_cephrbdmirrors.yaml"),
    },
    Bundled {
        key: "cephclient",
        label: "CephClient",
        api_version: "ceph.rook.io/v1",
        blurb: "Ceph credentials for a user or service account",
        source: include_str!("../bundled/ceph.rook.io_cephclients.yaml"),
    },
    Bundled {
        key: "cephbucketnotification",
        label: "CephBucketNotification",
        api_version: "ceph.rook.io/v1",
        blurb: "S3-style notification when a bucket object changes",
        source: include_str!("../bundled/ceph.rook.io_cephbucketnotifications.yaml"),
    },
    Bundled {
        key: "cephbuckettopic",
        label: "CephBucketTopic",
        api_version: "ceph.rook.io/v1",
        blurb: "Topic endpoint delivering CephBucketNotifications",
        source: include_str!("../bundled/ceph.rook.io_cephbuckettopics.yaml"),
    },
    Bundled {
        key: "cephcosidriver",
        label: "CephCOSIDriver",
        api_version: "ceph.rook.io/v1",
        blurb: "COSI driver sidecar serving object bucket claims",
        source: include_str!("../bundled/ceph.rook.io_cephcosidrivers.yaml"),
    },
    Bundled {
        key: "objectbucketclaim",
        label: "ObjectBucketClaim",
        api_version: "objectbucket.io/v1alpha1",
        blurb: "Provisions and claims an object bucket (S3-style)",
        source: include_str!("../bundled/objectbucket.io_objectbucketclaims.yaml"),
    },
    Bundled {
        key: "objectbucket",
        label: "ObjectBucket",
        api_version: "objectbucket.io/v1alpha1",
        blurb: "Provisioned object bucket bound to a claim",
        source: include_str!("../bundled/objectbucket.io_objectbuckets.yaml"),
    },
    // ---- Elastic (ECK) ----
    Bundled {
        key: "elasticsearch",
        label: "Elasticsearch",
        api_version: "elasticsearch.k8s.elastic.co/v1",
        blurb: "Elasticsearch cluster with its node sets and storage",
        source: include_str!("../bundled/elasticsearch.k8s.elastic.co_elasticsearches.yaml"),
    },
    Bundled {
        key: "kibana",
        label: "Kibana",
        api_version: "kibana.k8s.elastic.co/v1",
        blurb: "Kibana instance connected to an Elasticsearch",
        source: include_str!("../bundled/kibana.k8s.elastic.co_kibanas.yaml"),
    },
    Bundled {
        key: "agent",
        label: "Agent",
        api_version: "agent.k8s.elastic.co/v1alpha1",
        blurb: "Elastic Agent fleet shipping data to the stack",
        source: include_str!("../bundled/agent.k8s.elastic.co_agents.yaml"),
    },
    Bundled {
        key: "apmserver",
        label: "ApmServer",
        api_version: "apm.k8s.elastic.co/v1",
        blurb: "APM server receiving traces from instrumented apps",
        source: include_str!("../bundled/apm.k8s.elastic.co_apmservers.yaml"),
    },
    Bundled {
        key: "beat",
        label: "Beat",
        api_version: "beat.k8s.elastic.co/v1beta1",
        blurb: "Beat shipper (Filebeat, Metricbeat…) harvesting data",
        source: include_str!("../bundled/beat.k8s.elastic.co_beats.yaml"),
    },
    Bundled {
        key: "logstash",
        label: "Logstash",
        api_version: "logstash.k8s.elastic.co/v1alpha1",
        blurb: "Logstash pipeline ingesting and transforming data",
        source: include_str!("../bundled/logstash.k8s.elastic.co_logstashes.yaml"),
    },
    Bundled {
        key: "enterprisesearch",
        label: "EnterpriseSearch",
        api_version: "enterprisesearch.k8s.elastic.co/v1",
        blurb: "Elastic Enterprise Search (end-of-life 2024, listed for reference)",
        source: include_str!("../bundled/enterprisesearch.k8s.elastic.co_enterprisesearches.yaml"),
    },
    Bundled {
        key: "elasticmapsserver",
        label: "ElasticMapsServer",
        api_version: "maps.k8s.elastic.co/v1alpha1",
        blurb: "Elastic Maps Server rendering map layers",
        source: include_str!("../bundled/maps.k8s.elastic.co_elasticmapsservers.yaml"),
    },
    Bundled {
        key: "elasticsearchautoscaler",
        label: "ElasticsearchAutoscaler",
        api_version: "autoscaling.k8s.elastic.co/v1alpha1",
        blurb: "Autoscaling policy for an Elasticsearch node set",
        source: include_str!("../bundled/autoscaling.k8s.elastic.co_elasticsearchautoscalers.yaml"),
    },
    Bundled {
        key: "stackconfigpolicy",
        label: "StackConfigPolicy",
        api_version: "stackconfigpolicy.k8s.elastic.co/v1alpha1",
        blurb: "Secure default settings applied across the stack",
        source: include_str!("../bundled/stackconfigpolicy.k8s.elastic.co_stackconfigpolicies.yaml"),
    },
    Bundled {
        key: "packageregistry",
        label: "PackageRegistry",
        api_version: "packageregistry.k8s.elastic.co/v1alpha1",
        blurb: "Elastic Package Registry serving integration packages",
        source: include_str!("../bundled/packageregistry.k8s.elastic.co_packageregistries.yaml"),
    },
    Bundled {
        key: "autoopsagentpolicy",
        label: "AutoOpsAgentPolicy",
        api_version: "autoops.k8s.elastic.co/v1alpha1",
        blurb: "AutoOps policy enforced through an Elastic Agent",
        source: include_str!("../bundled/autoops.k8s.elastic.co_autoopsagentpolicies.yaml"),
    },
    // ---- Grafana Operator ----
    Bundled {
        key: "grafana",
        label: "Grafana",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Grafana instance deployed and managed by the operator",
        source: include_str!("../bundled/grafana.integreatly.org_grafanas.yaml"),
    },
    Bundled {
        key: "grafanadashboard",
        label: "GrafanaDashboard",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Dashboard JSON imported into a Grafana",
        source: include_str!("../bundled/grafana.integreatly.org_grafanadashboards.yaml"),
    },
    Bundled {
        key: "grafanadatasource",
        label: "GrafanaDatasource",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Data source (Prometheus, Loki…) imported into Grafana",
        source: include_str!("../bundled/grafana.integreatly.org_grafanadatasources.yaml"),
    },
    Bundled {
        key: "grafanaalertrulegroup",
        label: "GrafanaAlertRuleGroup",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Alert rule group with its evaluated expressions",
        source: include_str!("../bundled/grafana.integreatly.org_grafanaalertrulegroups.yaml"),
    },
    Bundled {
        key: "grafanacontactpoint",
        label: "GrafanaContactPoint",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Notification receiver for fired alerts",
        source: include_str!("../bundled/grafana.integreatly.org_grafanacontactpoints.yaml"),
    },
    Bundled {
        key: "grafanafolder",
        label: "GrafanaFolder",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Dashboard folder created in a Grafana",
        source: include_str!("../bundled/grafana.integreatly.org_grafanafolders.yaml"),
    },
    Bundled {
        key: "grafanalibrarypanel",
        label: "GrafanaLibraryPanel",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Reusable panel imported into Grafana",
        source: include_str!("../bundled/grafana.integreatly.org_grafanalibrarypanels.yaml"),
    },
    Bundled {
        key: "grafanamanifest",
        label: "GrafanaManifest",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Raw Grafana resource applied through the operator",
        source: include_str!("../bundled/grafana.integreatly.org_grafanamanifests.yaml"),
    },
    Bundled {
        key: "grafanamutetiming",
        label: "GrafanaMuteTiming",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Interval during which notifications are muted",
        source: include_str!("../bundled/grafana.integreatly.org_grafanamutetimings.yaml"),
    },
    Bundled {
        key: "grafananotificationpolicy",
        label: "GrafanaNotificationPolicy",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Root notification routing policy",
        source: include_str!("../bundled/grafana.integreatly.org_grafananotificationpolicies.yaml"),
    },
    Bundled {
        key: "grafananotificationpolicyroute",
        label: "GrafanaNotificationPolicyRoute",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Nested route in the notification policy tree",
        source: include_str!("../bundled/grafana.integreatly.org_grafananotificationpolicyroutes.yaml"),
    },
    Bundled {
        key: "grafananotificationtemplate",
        label: "GrafanaNotificationTemplate",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Go template for notification message content",
        source: include_str!("../bundled/grafana.integreatly.org_grafananotificationtemplates.yaml"),
    },
    Bundled {
        key: "grafanaserviceaccount",
        label: "GrafanaServiceAccount",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Grafana service account with its tokens",
        source: include_str!("../bundled/grafana.integreatly.org_grafanaserviceaccounts.yaml"),
    },
    Bundled {
        key: "grafanasilence",
        label: "GrafanaSilence",
        api_version: "grafana.integreatly.org/v1beta1",
        blurb: "Silences alerts matching labels for a period",
        source: include_str!("../bundled/grafana.integreatly.org_grafanasilences.yaml"),
    },
    // ---- Loki Operator ----
    Bundled {
        key: "lokistack",
        label: "LokiStack",
        api_version: "loki.grafana.com/v1",
        blurb: "Scalable Loki log aggregation with storage and ruler",
        source: include_str!("../bundled/loki.grafana.com_lokistacks.yaml"),
    },
    Bundled {
        key: "alertingrule",
        label: "AlertingRule",
        api_version: "loki.grafana.com/v1",
        blurb: "Alerting rules evaluated by the Loki ruler",
        source: include_str!("../bundled/loki.grafana.com_alertingrules.yaml"),
    },
    Bundled {
        key: "recordingrule",
        label: "RecordingRule",
        api_version: "loki.grafana.com/v1",
        blurb: "Recording rules producing new Loki metrics",
        source: include_str!("../bundled/loki.grafana.com_recordingrules.yaml"),
    },
    Bundled {
        key: "rulerconfig",
        label: "RulerConfig",
        api_version: "loki.grafana.com/v1",
        blurb: "External URL and tenant limits for rule evaluation",
        source: include_str!("../bundled/loki.grafana.com_rulerconfigs.yaml"),
    },
    // ---- OpenTelemetry ----
    Bundled {
        key: "opentelemetrycollector",
        label: "OpenTelemetryCollector",
        api_version: "opentelemetry.io/v1beta1",
        blurb: "OTel collector pipeline: receivers, processors, exporters",
        source: include_str!("../bundled/opentelemetry.io_opentelemetrycollectors.yaml"),
    },
    Bundled {
        key: "targetallocator",
        label: "TargetAllocator",
        api_version: "opentelemetry.io/v1alpha1",
        blurb: "Distributes scrape targets across collector shards",
        source: include_str!("../bundled/opentelemetry.io_targetallocators.yaml"),
    },
    Bundled {
        key: "opampbridge",
        label: "OpAMPBridge",
        api_version: "opentelemetry.io/v1alpha1",
        blurb: "OpAMP bridge managing collectors remotely",
        source: include_str!("../bundled/opentelemetry.io_opampbridges.yaml"),
    },
    // ---- Cilium ----
    Bundled {
        key: "ciliumnetworkpolicy",
        label: "CiliumNetworkPolicy",
        api_version: "cilium.io/v2",
        blurb: "L3/L4/L7 policy with identity-based rules",
        source: include_str!("../bundled/cilium.io_ciliumnetworkpolicies.yaml"),
    },
    Bundled {
        key: "ciliumclusterwidenetworkpolicy",
        label: "CiliumClusterwideNetworkPolicy",
        api_version: "cilium.io/v2",
        blurb: "Cluster-wide identity-based network policy",
        source: include_str!("../bundled/cilium.io_ciliumclusterwidenetworkpolicies.yaml"),
    },
    Bundled {
        key: "ciliumcidrgroup",
        label: "CiliumCIDRGroup",
        api_version: "cilium.io/v2",
        blurb: "Named CIDR set referenced by policies",
        source: include_str!("../bundled/cilium.io_ciliumcidrgroups.yaml"),
    },
    Bundled {
        key: "ciliumlocalredirectpolicy",
        label: "CiliumLocalRedirectPolicy",
        api_version: "cilium.io/v2",
        blurb: "Redirects local traffic to a frontend/backend",
        source: include_str!("../bundled/cilium.io_ciliumlocalredirectpolicies.yaml"),
    },
    Bundled {
        key: "ciliumegressgatewaypolicy",
        label: "CiliumEgressGatewayPolicy",
        api_version: "cilium.io/v2",
        blurb: "Routes egress traffic through a gateway node",
        source: include_str!("../bundled/cilium.io_ciliumegressgatewaypolicies.yaml"),
    },
    Bundled {
        key: "ciliumloadbalancerippool",
        label: "CiliumLoadBalancerIPPool",
        api_version: "cilium.io/v2",
        blurb: "IP pool Service load balancers allocate from",
        source: include_str!("../bundled/cilium.io_ciliumloadbalancerippools.yaml"),
    },
    Bundled {
        key: "ciliumbgpadvertisement",
        label: "CiliumBGPAdvertisement",
        api_version: "cilium.io/v2",
        blurb: "BGP prefixes advertised by a peering policy",
        source: include_str!("../bundled/cilium.io_ciliumbgpadvertisements.yaml"),
    },
    Bundled {
        key: "ciliumbgpclusterconfig",
        label: "CiliumBGPClusterConfig",
        api_version: "cilium.io/v2",
        blurb: "BGP peers and protocol options for the cluster",
        source: include_str!("../bundled/cilium.io_ciliumbgpclusterconfigs.yaml"),
    },
    Bundled {
        key: "ciliumbgppeerconfig",
        label: "CiliumBGPPeerConfig",
        api_version: "cilium.io/v2",
        blurb: "Per-peer BGP options (timers, auth, families)",
        source: include_str!("../bundled/cilium.io_ciliumbgppeerconfigs.yaml"),
    },
    Bundled {
        key: "ciliumbgpnodeconfig",
        label: "CiliumBGPNodeConfig",
        api_version: "cilium.io/v2",
        blurb: "Per-node BGP configuration (operator-managed)",
        source: include_str!("../bundled/cilium.io_ciliumbgpnodeconfigs.yaml"),
    },
    Bundled {
        key: "ciliumbgpnodeconfigoverride",
        label: "CiliumBGPNodeConfigOverride",
        api_version: "cilium.io/v2",
        blurb: "Node-specific overrides of the BGP configuration",
        source: include_str!("../bundled/cilium.io_ciliumbgpnodeconfigoverrides.yaml"),
    },
    Bundled {
        key: "ciliumclusterwideenvoyconfig",
        label: "CiliumClusterwideEnvoyConfig",
        api_version: "cilium.io/v2",
        blurb: "Cluster-wide Envoy listeners and routes",
        source: include_str!("../bundled/cilium.io_ciliumclusterwideenvoyconfigs.yaml"),
    },
    Bundled {
        key: "ciliumenvoyconfig",
        label: "CiliumEnvoyConfig",
        api_version: "cilium.io/v2",
        blurb: "Namespaced Envoy listeners, routes and clusters",
        source: include_str!("../bundled/cilium.io_ciliumenvoyconfigs.yaml"),
    },
    Bundled {
        key: "ciliumnodeconfig",
        label: "CiliumNodeConfig",
        api_version: "cilium.io/v2",
        blurb: "Per-node Cilium configuration overrides",
        source: include_str!("../bundled/cilium.io_ciliumnodeconfigs.yaml"),
    },
];

/// Section of the startup menu a resource belongs to, derived from its
/// apiVersion — each ecosystem is a separate page of the drill-down menu.
pub fn section(api_version: &str) -> &'static str {
    if api_version.contains("cnpg") {
        "CloudNativePG"
    } else if api_version.contains("vault") || api_version.contains("hashicorp") {
        "HashiCorp Vault"
    } else if api_version.contains("argoproj") || api_version.contains("argocd") {
        "ArgoCD"
    } else if api_version.contains("kyverno") || api_version.contains("wgpolicyk8s") {
        "Kyverno"
    } else if api_version.contains("gateway.networking") {
        "Gateway API"
    } else if api_version.contains("capsule") {
        "Capsule (multi-tenant Kubernetes)"
    } else if api_version.contains("keda") {
        "KEDA (event-driven autoscaler)"
    } else if api_version.contains("cert-manager") {
        "cert-manager"
    } else if api_version.contains("monitoring.coreos.com") {
        "Prometheus Operator"
    } else if api_version.contains("jaegertracing") {
        "Jaeger"
    } else if api_version.contains("velero.io") {
        "Velero"
    } else if api_version.contains("ceph.rook.io") || api_version.contains("objectbucket.io") {
        "Rook Ceph"
    } else if api_version.contains("elastic.co") {
        "Elastic (ECK)"
    } else if api_version.contains("grafana.integreatly") {
        "Grafana Operator"
    } else if api_version.contains("loki.grafana") {
        "Loki Operator"
    } else if api_version.contains("opentelemetry.io") {
        "OpenTelemetry"
    } else if api_version.contains("cilium.io") {
        "Cilium"
    } else {
        "Native Kubernetes"
    }
}

/// The section a registry entry belongs to. The apiVersion alone cannot tell
/// Argo Rollouts kinds from ArgoCD's — both live in argoproj.io/v1alpha1 —
/// so a key-level override table is consulted first.
pub fn section_of(b: &Bundled) -> &'static str {
    const SECTION_KEYS: &[(&str, &str)] = &[
        ("rollout", "Argo Rollouts"),
        ("analysisrun", "Argo Rollouts"),
        ("analysistemplate", "Argo Rollouts"),
        ("clusteranalysistemplate", "Argo Rollouts"),
        ("experiment", "Argo Rollouts"),
        ("rolloutplugin", "Argo Rollouts"),
    ];
    if let Some((_, name)) = SECTION_KEYS.iter().find(|(k, _)| *k == b.key) {
        return name;
    }
    section(b.api_version)
}

/// The drill-down menu: each ecosystem in registry order with the indices of
/// its bundled kinds.
pub fn sections() -> Vec<(&'static str, Vec<usize>)> {
    let mut out: Vec<(&'static str, Vec<usize>)> = Vec::new();
    for (i, b) in BUNDLED.iter().enumerate() {
        let s = section_of(b);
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
