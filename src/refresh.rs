//! `crdforge refresh` — re-downloads the CRD schemas (the machine-readable
//! documentation the tool parses) into a directory, covering every bundled
//! source: CloudNativePG, the bank-vaults Vault operator, HashiCorp's Vault
//! Secrets Operator, the Kubernetes Gateway API, Capsule, KEDA, cert-manager,
//! Argo CD (core kinds plus the operator and its satellite projects), Kyverno
//! (policy, declarative-policy and report kinds), the Prometheus Operator
//! (monitoring.coreos.com), the Jaeger operator (jaegertracing.io), Argo
//! Rollouts, Velero, Rook Ceph, Elastic (ECK), the Grafana operator, the Loki
//! operator, the OpenTelemetry operator, Cilium, and the native Kubernetes
//! OpenAPI spec (extracted per-kind by [`crate::native`]).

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
    // Argo Rollouts — progressive delivery
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/rollout-crd.yaml", "argoproj.io_rollouts.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/analysis-run-crd.yaml", "argoproj.io_analysisruns.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/analysis-template-crd.yaml", "argoproj.io_analysistemplates.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/cluster-analysis-template-crd.yaml", "argoproj.io_clusteranalysistemplates.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/experiment-crd.yaml", "argoproj.io_experiments.yaml"),
    ("https://raw.githubusercontent.com/argoproj/argo-rollouts/master/manifests/crds/rollout-plugin-crd.yaml", "argoproj.io_rolloutplugins.yaml"),
    // Velero — backup and disaster recovery
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_backups.yaml", "velero.io_backups.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_restores.yaml", "velero.io_restores.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_schedules.yaml", "velero.io_schedules.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_backupstoragelocations.yaml", "velero.io_backupstoragelocations.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_volumesnapshotlocations.yaml", "velero.io_volumesnapshotlocations.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_backuprepositories.yaml", "velero.io_backuprepositories.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_deletebackuprequests.yaml", "velero.io_deletebackuprequests.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_downloadrequests.yaml", "velero.io_downloadrequests.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_podvolumebackups.yaml", "velero.io_podvolumebackups.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_podvolumerestores.yaml", "velero.io_podvolumerestores.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v1/bases/velero.io_serverstatusrequests.yaml", "velero.io_serverstatusrequests.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v2alpha1/bases/velero.io_datauploads.yaml", "velero.io_datauploads.yaml"),
    ("https://raw.githubusercontent.com/velero-io/velero/main/config/crd/v2alpha1/bases/velero.io_datadownloads.yaml", "velero.io_datadownloads.yaml"),
    // Elastic (ECK) — every kind lives in its own apiVersion group
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/elasticsearch.k8s.elastic.co_elasticsearches.yaml", "elasticsearch.k8s.elastic.co_elasticsearches.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/kibana.k8s.elastic.co_kibanas.yaml", "kibana.k8s.elastic.co_kibanas.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/agent.k8s.elastic.co_agents.yaml", "agent.k8s.elastic.co_agents.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/apm.k8s.elastic.co_apmservers.yaml", "apm.k8s.elastic.co_apmservers.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/beat.k8s.elastic.co_beats.yaml", "beat.k8s.elastic.co_beats.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/logstash.k8s.elastic.co_logstashes.yaml", "logstash.k8s.elastic.co_logstashes.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/enterprisesearch.k8s.elastic.co_enterprisesearches.yaml", "enterprisesearch.k8s.elastic.co_enterprisesearches.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/maps.k8s.elastic.co_elasticmapsservers.yaml", "maps.k8s.elastic.co_elasticmapsservers.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/autoscaling.k8s.elastic.co_elasticsearchautoscalers.yaml", "autoscaling.k8s.elastic.co_elasticsearchautoscalers.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/stackconfigpolicy.k8s.elastic.co_stackconfigpolicies.yaml", "stackconfigpolicy.k8s.elastic.co_stackconfigpolicies.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/packageregistry.k8s.elastic.co_packageregistries.yaml", "packageregistry.k8s.elastic.co_packageregistries.yaml"),
    ("https://raw.githubusercontent.com/elastic/cloud-on-k8s/main/config/crds/v1/resources/autoops.k8s.elastic.co_autoopsagentpolicies.yaml", "autoops.k8s.elastic.co_autoopsagentpolicies.yaml"),
    // Grafana operator
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanas.yaml", "grafana.integreatly.org_grafanas.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanadashboards.yaml", "grafana.integreatly.org_grafanadashboards.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanadatasources.yaml", "grafana.integreatly.org_grafanadatasources.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanaalertrulegroups.yaml", "grafana.integreatly.org_grafanaalertrulegroups.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanacontactpoints.yaml", "grafana.integreatly.org_grafanacontactpoints.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanafolders.yaml", "grafana.integreatly.org_grafanafolders.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanalibrarypanels.yaml", "grafana.integreatly.org_grafanalibrarypanels.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanamanifests.yaml", "grafana.integreatly.org_grafanamanifests.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanamutetimings.yaml", "grafana.integreatly.org_grafanamutetimings.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafananotificationpolicies.yaml", "grafana.integreatly.org_grafananotificationpolicies.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafananotificationpolicyroutes.yaml", "grafana.integreatly.org_grafananotificationpolicyroutes.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafananotificationtemplates.yaml", "grafana.integreatly.org_grafananotificationtemplates.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanaserviceaccounts.yaml", "grafana.integreatly.org_grafanaserviceaccounts.yaml"),
    ("https://raw.githubusercontent.com/grafana/grafana-operator/master/config/crd/bases/grafana.integreatly.org_grafanasilences.yaml", "grafana.integreatly.org_grafanasilences.yaml"),
    // Loki operator
    ("https://raw.githubusercontent.com/grafana-community/loki-operator/main/config/crd/bases/loki.grafana.com_lokistacks.yaml", "loki.grafana.com_lokistacks.yaml"),
    ("https://raw.githubusercontent.com/grafana-community/loki-operator/main/config/crd/bases/loki.grafana.com_alertingrules.yaml", "loki.grafana.com_alertingrules.yaml"),
    ("https://raw.githubusercontent.com/grafana-community/loki-operator/main/config/crd/bases/loki.grafana.com_recordingrules.yaml", "loki.grafana.com_recordingrules.yaml"),
    ("https://raw.githubusercontent.com/grafana-community/loki-operator/main/config/crd/bases/loki.grafana.com_rulerconfigs.yaml", "loki.grafana.com_rulerconfigs.yaml"),
    // OpenTelemetry operator
    ("https://raw.githubusercontent.com/open-telemetry/opentelemetry-operator/main/config/crd/bases/opentelemetry.io_opentelemetrycollectors.yaml", "opentelemetry.io_opentelemetrycollectors.yaml"),
    ("https://raw.githubusercontent.com/open-telemetry/opentelemetry-operator/main/config/crd/bases/opentelemetry.io_targetallocators.yaml", "opentelemetry.io_targetallocators.yaml"),
    ("https://raw.githubusercontent.com/open-telemetry/opentelemetry-operator/main/config/crd/bases/opentelemetry.io_opampbridges.yaml", "opentelemetry.io_opampbridges.yaml"),
    // Cilium — cilium.io/v2 kinds (agent-owned status kinds excluded)
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumnetworkpolicies.yaml", "cilium.io_ciliumnetworkpolicies.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumclusterwidenetworkpolicies.yaml", "cilium.io_ciliumclusterwidenetworkpolicies.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumcidrgroups.yaml", "cilium.io_ciliumcidrgroups.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumlocalredirectpolicies.yaml", "cilium.io_ciliumlocalredirectpolicies.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumegressgatewaypolicies.yaml", "cilium.io_ciliumegressgatewaypolicies.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumloadbalancerippools.yaml", "cilium.io_ciliumloadbalancerippools.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumbgpadvertisements.yaml", "cilium.io_ciliumbgpadvertisements.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumbgpclusterconfigs.yaml", "cilium.io_ciliumbgpclusterconfigs.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumbgppeerconfigs.yaml", "cilium.io_ciliumbgppeerconfigs.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumbgpnodeconfigs.yaml", "cilium.io_ciliumbgpnodeconfigs.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumbgpnodeconfigoverrides.yaml", "cilium.io_ciliumbgpnodeconfigoverrides.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumclusterwideenvoyconfigs.yaml", "cilium.io_ciliumclusterwideenvoyconfigs.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumenvoyconfigs.yaml", "cilium.io_ciliumenvoyconfigs.yaml"),
    ("https://raw.githubusercontent.com/cilium/cilium/main/pkg/k8s/apis/cilium.io/client/crds/v2/ciliumnodeconfigs.yaml", "cilium.io_ciliumnodeconfigs.yaml"),
];

/// Single-file CRD bundles: downloaded once, split at every top-level `---`
/// document marker, and written per kind as `<group>_<plural>.yaml` — the
/// same naming the per-kind downloads use. (Rook publishes its Ceph CRDs as
/// one file; the objectbucket.io claim kinds ship inside the same bundle.)
const BUNDLES: &[&str] = &[
    "https://raw.githubusercontent.com/rook/rook/master/deploy/examples/crds.yaml",
];

/// Splits a multi-document CRD bundle into per-kind files. Each document is
/// written verbatim (byte-identical to the upstream bundle); the name comes
/// from the CRD's `metadata.name` (`<plural>.<group>`), re-ordered to the
/// registry's `<group>_<plural>.yaml` convention.
fn split_bundle(text: &str, out: &Path) -> Result<usize> {
    // gather raw document chunks, splitting on top-level markers only
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for line in text.split('\n') {
        if line == "---" {
            chunks.push(std::mem::take(&mut cur));
        } else {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    chunks.push(cur);

    let mut written = 0;
    for chunk in chunks {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            continue;
        }
        // identify the chunk, then write it back verbatim
        let doc: serde_json::Value = serde_yaml::from_str(trimmed)
            .with_context(|| "a document of the CRD bundle is not valid YAML")?;
        if doc.get("kind").and_then(|k| k.as_str()) != Some("CustomResourceDefinition") {
            continue;
        }
        let Some((plural, group)) = doc
            .pointer("/metadata/name")
            .and_then(|n| n.as_str())
            .and_then(|n| n.split_once('.'))
        else {
            continue; // a CRD name is always `<plural>.<group>`
        };
        let dest = out.join(format!("{group}_{plural}.yaml"));
        let mut body = trimmed.to_string();
        body.push('\n'); // conventional POSIX final newline
        fs::write(&dest, &body).with_context(|| format!("writing {}", dest.display()))?;
        println!("  wrote {} ({} bytes)", dest.display(), body.len());
        written += 1;
    }
    Ok(written)
}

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
    for url in BUNDLES {
        println!("fetching {url}");
        let body: String = ureq::get(url)
            .call()
            .with_context(|| format!("requesting {url}"))?
            .into_string()
            .with_context(|| format!("reading {url}"))?;
        split_bundle(&body, out)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_bundle_names_files_and_writes_verbatim() {
        let bundle = concat!(
            "---\n",
            "apiVersion: apiextensions.k8s.io/v1\n",
            "kind: CustomResourceDefinition\n",
            "metadata:\n",
            "  name: widgets.example.io\n",
            "spec:\n",
            "  group: example.io\n",
            "---\n",
            "# an unrelated document is skipped\n",
            "kind: ConfigMap\n",
        );
        let dir = std::env::temp_dir().join("crdforge-refresh-test");
        std::fs::create_dir_all(&dir).unwrap();
        let n = split_bundle(bundle, &dir).unwrap();
        assert_eq!(n, 1, "only the CRD document is written");
        let out = dir.join("example.io_widgets.yaml");
        let body = std::fs::read_to_string(&out).unwrap();
        assert!(
            body.starts_with("apiVersion: apiextensions.k8s.io/v1"),
            "written verbatim"
        );
        assert!(body.ends_with("  group: example.io\n"), "final newline kept");
    }
}
