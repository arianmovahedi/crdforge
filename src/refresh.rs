//! `crdforge refresh` — re-downloads the CRD schemas (the machine-readable
//! documentation the tool parses) into a directory, covering every bundled
//! source: CloudNativePG, the bank-vaults Vault operator, HashiCorp's Vault
//! Secrets Operator, the Kubernetes Gateway API, Capsule, KEDA, cert-manager,
//! Argo CD (core kinds plus the operator and its satellite projects), Kyverno
//! (policy, declarative-policy and report kinds), the Prometheus Operator
//! (monitoring.coreos.com), the Jaeger operator (jaegertracing.io), and the
//! native Kubernetes OpenAPI spec (extracted per-kind by [`crate::native`]).

use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// (download URL, bundled file name)
const FILES: &[(&str, &str)] = &[
    // CloudNativePG — all eleven published CRDs
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_clusters.yaml", "postgresql.cnpg.io_clusters.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_backups.yaml", "postgresql.cnpg.io_backups.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_scheduledbackups.yaml", "postgresql.cnpg.io_scheduledbackups.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_poolers.yaml", "postgresql.cnpg.io_poolers.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_imagecatalogs.yaml", "postgresql.cnpg.io_imagecatalogs.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_clusterimagecatalogs.yaml", "postgresql.cnpg.io_clusterimagecatalogs.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_databases.yaml", "postgresql.cnpg.io_databases.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_databaseroles.yaml", "postgresql.cnpg.io_databaseroles.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_failoverquorums.yaml", "postgresql.cnpg.io_failoverquorums.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_publications.yaml", "postgresql.cnpg.io_publications.yaml"),
    ("https://raw.githubusercontent.com/cloudnative-pg/cloudnative-pg/main/config/crd/bases/postgresql.cnpg.io_subscriptions.yaml", "postgresql.cnpg.io_subscriptions.yaml"),
    // bank-vaults Vault operator
    ("https://raw.githubusercontent.com/bank-vaults/vault-operator/main/deploy/crd/bases/vault.banzaicloud.com_vaults.yaml", "vault.banzaicloud.com_vaults.yaml"),
    // HashiCorp Vault Secrets Operator — all five published CRDs
    ("https://raw.githubusercontent.com/hashicorp/vault-secrets-operator/main/config/crd/bases/secrets.hashicorp.com_vaultconnections.yaml", "secrets.hashicorp.com_vaultconnections.yaml"),
    ("https://raw.githubusercontent.com/hashicorp/vault-secrets-operator/main/config/crd/bases/secrets.hashicorp.com_vaultauths.yaml", "secrets.hashicorp.com_vaultauths.yaml"),
    ("https://raw.githubusercontent.com/hashicorp/vault-secrets-operator/main/config/crd/bases/secrets.hashicorp.com_vaultstaticsecrets.yaml", "secrets.hashicorp.com_vaultstaticsecrets.yaml"),
    ("https://raw.githubusercontent.com/hashicorp/vault-secrets-operator/main/config/crd/bases/secrets.hashicorp.com_vaultdynamicsecrets.yaml", "secrets.hashicorp.com_vaultdynamicsecrets.yaml"),
    ("https://raw.githubusercontent.com/hashicorp/vault-secrets-operator/main/config/crd/bases/secrets.hashicorp.com_vaultpkisecrets.yaml", "secrets.hashicorp.com_vaultpkisecrets.yaml"),
    // Gateway API (Kubernetes SIG)
    ("https://raw.githubusercontent.com/kubernetes-sigs/gateway-api/main/config/crd/standard/gateway.networking.k8s.io_gatewayclasses.yaml", "gateway.networking.k8s.io_gatewayclasses.yaml"),
    ("https://raw.githubusercontent.com/kubernetes-sigs/gateway-api/main/config/crd/standard/gateway.networking.k8s.io_gateways.yaml", "gateway.networking.k8s.io_gateways.yaml"),
    ("https://raw.githubusercontent.com/kubernetes-sigs/gateway-api/main/config/crd/standard/gateway.networking.k8s.io_httproutes.yaml", "gateway.networking.k8s.io_httproutes.yaml"),
    ("https://raw.githubusercontent.com/kubernetes-sigs/gateway-api/main/config/crd/standard/gateway.networking.k8s.io_grpcroutes.yaml", "gateway.networking.k8s.io_grpcroutes.yaml"),
    ("https://raw.githubusercontent.com/kubernetes-sigs/gateway-api/main/config/crd/standard/gateway.networking.k8s.io_referencegrants.yaml", "gateway.networking.k8s.io_referencegrants.yaml"),
    // Capsule (multi-tenant Kubernetes operator)
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_tenants.yaml", "capsule.clastix.io_tenants.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_capsuleconfigurations.yaml", "capsule.clastix.io_capsuleconfigurations.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_tenantresources.yaml", "capsule.clastix.io_tenantresources.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_globaltenantresources.yaml", "capsule.clastix.io_globaltenantresources.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_customquotas.yaml", "capsule.clastix.io_customquotas.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_globalcustomquotas.yaml", "capsule.clastix.io_globalcustomquotas.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_resourcepools.yaml", "capsule.clastix.io_resourcepools.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_resourcepoolclaims.yaml", "capsule.clastix.io_resourcepoolclaims.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_quantityledgers.yaml", "capsule.clastix.io_quantityledgers.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_globalresourcequotas.yaml", "capsule.clastix.io_globalresourcequotas.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_tenantowners.yaml", "capsule.clastix.io_tenantowners.yaml"),
    ("https://raw.githubusercontent.com/projectcapsule/capsule/main/charts/capsule/crds/capsule.clastix.io_rulestatuses.yaml", "capsule.clastix.io_rulestatuses.yaml"),
    // KEDA (Kubernetes Event-driven Autoscaler)
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/keda.sh_scaledobjects.yaml", "keda.sh_scaledobjects.yaml"),
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/keda.sh_scaledjobs.yaml", "keda.sh_scaledjobs.yaml"),
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/keda.sh_triggerauthentications.yaml", "keda.sh_triggerauthentications.yaml"),
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/keda.sh_clustertriggerauthentications.yaml", "keda.sh_clustertriggerauthentications.yaml"),
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/eventing.keda.sh_cloudeventsources.yaml", "eventing.keda.sh_cloudeventsources.yaml"),
    ("https://raw.githubusercontent.com/kedacore/keda/main/config/crd/bases/eventing.keda.sh_clustercloudeventsources.yaml", "eventing.keda.sh_clustercloudeventsources.yaml"),
    // cert-manager
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/cert-manager.io_certificates.yaml", "cert-manager.io_certificates.yaml"),
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/cert-manager.io_issuers.yaml", "cert-manager.io_issuers.yaml"),
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/cert-manager.io_clusterissuers.yaml", "cert-manager.io_clusterissuers.yaml"),
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/cert-manager.io_certificaterequests.yaml", "cert-manager.io_certificaterequests.yaml"),
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/acme.cert-manager.io_challenges.yaml", "acme.cert-manager.io_challenges.yaml"),
    ("https://raw.githubusercontent.com/cert-manager/cert-manager/master/deploy/crds/acme.cert-manager.io_orders.yaml", "acme.cert-manager.io_orders.yaml"),
    // Argo CD — the core GitOps kinds from the argo-cd repo
    ("https://raw.githubusercontent.com/argoproj/argo-cd/master/manifests/crds/application-crd.yaml", "argoproj.io_applications.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-cd/master/manifests/crds/applicationset-crd.yaml", "argoproj.io_applicationsets.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-cd/master/manifests/crds/appproject-crd.yaml", "argoproj.io_appprojects.yaml"),
    // Argo CD operator and its satellite kinds (image updater, notifications)
    ("https://raw.githubusercontent.com/argoproj-labs/argocd-operator/master/config/crd/bases/argoproj.io_argocds.yaml", "argoproj.io_argocds.yaml"),
    ("https://raw.githubusercontent.com/argoproj-labs/argocd-operator/master/config/crd/bases/argoproj.io_argocdexports.yaml", "argoproj.io_argocdexports.yaml"),
    ("https://raw.githubusercontent.com/argoproj-labs/argocd-operator/master/config/crd/bases/argoproj.io_namespacemanagements.yaml", "argoproj.io_namespacemanagements.yaml"),
    ("https://raw.githubusercontent.com/argoproj-labs/argocd-operator/master/config/crd/bases/argoproj.io_notificationsconfigurations.yaml", "argoproj.io_notificationsconfigurations.yaml"),
    ("https://raw.githubusercontent.com/argoproj-labs/argocd-operator/master/config/crd/bases/argocd-image-updater.argoproj.io_imageupdaters.yaml", "argocd-image-updater.argoproj.io_imageupdaters.yaml"),
    // Kyverno — policy kinds (kyverno.io)
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_clusterpolicies.yaml", "kyverno.io_clusterpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_policies.yaml", "kyverno.io_policies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_cleanuppolicies.yaml", "kyverno.io_cleanuppolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_clustercleanuppolicies.yaml", "kyverno.io_clustercleanuppolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_policyexceptions.yaml", "kyverno.io_policyexceptions.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_globalcontextentries.yaml", "kyverno.io_globalcontextentries.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/kyverno/kyverno.io_updaterequests.yaml", "kyverno.io_updaterequests.yaml"),
    // Kyverno — the declarative policy API (policies.kyverno.io)
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_validatingpolicies.yaml", "policies.kyverno.io_validatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_namespacedvalidatingpolicies.yaml", "policies.kyverno.io_namespacedvalidatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_mutatingpolicies.yaml", "policies.kyverno.io_mutatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_namespacedmutatingpolicies.yaml", "policies.kyverno.io_namespacedmutatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_generatingpolicies.yaml", "policies.kyverno.io_generatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_namespacedgeneratingpolicies.yaml", "policies.kyverno.io_namespacedgeneratingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_deletingpolicies.yaml", "policies.kyverno.io_deletingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_namespaceddeletingpolicies.yaml", "policies.kyverno.io_namespaceddeletingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_imagevalidatingpolicies.yaml", "policies.kyverno.io_imagevalidatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_namespacedimagevalidatingpolicies.yaml", "policies.kyverno.io_namespacedimagevalidatingpolicies.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policies.kyverno.io/policies.kyverno.io_policyexceptions.yaml", "policies.kyverno.io_policyexceptions.yaml"),
    // Kyverno — report objects (written by the engine, listed for reference)
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policyreport/wgpolicyk8s.io_policyreports.yaml", "wgpolicyk8s.io_policyreports.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/policyreport/wgpolicyk8s.io_clusterpolicyreports.yaml", "wgpolicyk8s.io_clusterpolicyreports.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/reports/reports.kyverno.io_ephemeralreports.yaml", "reports.kyverno.io_ephemeralreports.yaml"),
    ("https://raw.githubusercontent.com/kyverno/kyverno/main/config/crds/reports/reports.kyverno.io_clusterephemeralreports.yaml", "reports.kyverno.io_clusterephemeralreports.yaml"),
    // Prometheus Operator — all ten monitoring.coreos.com CRDs
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_prometheuses.yaml", "monitoring.coreos.com_prometheuses.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_alertmanagers.yaml", "monitoring.coreos.com_alertmanagers.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_prometheusrules.yaml", "monitoring.coreos.com_prometheusrules.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_servicemonitors.yaml", "monitoring.coreos.com_servicemonitors.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_podmonitors.yaml", "monitoring.coreos.com_podmonitors.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_probes.yaml", "monitoring.coreos.com_probes.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_thanosrulers.yaml", "monitoring.coreos.com_thanosrulers.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_scrapeconfigs.yaml", "monitoring.coreos.com_scrapeconfigs.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_prometheusagents.yaml", "monitoring.coreos.com_prometheusagents.yaml"),
    ("https://raw.githubusercontent.com/prometheus-operator/prometheus-operator/main/example/prometheus-operator-crd/monitoring.coreos.com_alertmanagerconfigs.yaml", "monitoring.coreos.com_alertmanagerconfigs.yaml"),
    // Jaeger operator
    ("https://raw.githubusercontent.com/jaegertracing/jaeger-operator/main/config/crd/bases/jaegertracing.io_jaegers.yaml", "jaegertracing.io_jaegers.yaml"),
];

pub fn run(out: &Path) -> Result<()> {
    fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    for (url, name) in FILES {
        println!("fetching {url}");
        let body: String = ureq::get(url)
            .call()
            .with_context(|| format!("requesting {url}"))?
            .into_string()
            .with_context(|| format!("reading {url}"))?;
        let dest = out.join(name);
        fs::write(&dest, &body).with_context(|| format!("writing {}", dest.display()))?;
        println!("  wrote {} ({} bytes)", dest.display(), body.len());
    }

    // Native Kubernetes objects: extract each registered kind from the
    // published OpenAPI spec into a CRD-shaped file.
    println!("fetching {}", crate::native::SWAGGER_URL);
    let swagger: String = ureq::get(crate::native::SWAGGER_URL)
        .call()
        .with_context(|| format!("requesting {}", crate::native::SWAGGER_URL))?
        .into_string()
        .with_context(|| "reading the Kubernetes OpenAPI spec")?;
    crate::native::extract(&swagger, out)?;
    println!("\nDone. Rebuild the binary to pick up the refreshed schemas: cargo build --release");
    Ok(())
}
