# crdforge

An interactive terminal tool that scaffolds and edits **Kubernetes
custom-resource and core-object manifests by asking you questions** — with
every option, its documentation, defaults and allowed values parsed straight
from the published schemas.

The startup menu is a two-level drill-down grouped by apiVersion: pick an
ecosystem (**CloudNativePG**, **HashiCorp Vault**, **Native Kubernetes**,
**Gateway API**, **Capsule**, **KEDA**, **cert-manager**, **ArgoCD**, **Argo
Rollouts**, **Kyverno**, **Prometheus Operator**, **Jaeger**, **Velero**,
**Rook Ceph**, **Elastic (ECK)**, **Grafana Operator**, **Loki Operator**,
**OpenTelemetry**, **Cilium**), then the kind — or
press `/` on any menu page to search kinds by name, blurb or apiVersion and
jump straight in (exact name matches rank first). A dedicated **kubectl
command builder** rides along on the menu: it assembles kubectl commands
interactively, with a JSONPath helper, one-key clipboard copy and one-key
run against your current context.

## Supported resources

| Resource | API version | Purpose |
|---|---|---|
| **CloudNativePG** | | |
| `Cluster` | postgresql.cnpg.io/v1 | Highly available PostgreSQL database cluster |
| `Backup` | postgresql.cnpg.io/v1 | On-demand backup of a Cluster |
| `ScheduledBackup` | postgresql.cnpg.io/v1 | Scheduled (cron) recurring backups |
| `Pooler` | postgresql.cnpg.io/v1 | PgBouncer connection pooler for a Cluster |
| `ImageCatalog` | postgresql.cnpg.io/v1 | Namespace-scoped PostgreSQL image catalog |
| `ClusterImageCatalog` | postgresql.cnpg.io/v1 | Cluster-wide PostgreSQL image catalog |
| `Database` | postgresql.cnpg.io/v1 | PostgreSQL database managed by a Cluster |
| `DatabaseRole` | postgresql.cnpg.io/v1 | PostgreSQL role managed by a Cluster |
| `FailoverQuorum` | postgresql.cnpg.io/v1 | Failover quorum configuration of a Cluster |
| `Publication` | postgresql.cnpg.io/v1 | PostgreSQL publication managed by a Cluster |
| `Subscription` | postgresql.cnpg.io/v1 | PostgreSQL subscription managed by a Cluster |
| **HashiCorp Vault** | | |
| `Vault` | vault.banzaicloud.com/v1alpha1 | Vault cluster managed by the bank-vaults operator |
| `VaultConnection` | secrets.hashicorp.com/v1beta1 | Vault server connection details (Vault Secrets Operator) |
| `VaultAuth` | secrets.hashicorp.com/v1beta1 | VSO authentication method |
| `VaultStaticSecret` | secrets.hashicorp.com/v1beta1 | Syncs a static secret from Vault |
| `VaultDynamicSecret` | secrets.hashicorp.com/v1beta1 | Syncs a dynamic secret lease from Vault |
| `VaultPKISecret` | secrets.hashicorp.com/v1beta1 | Syncs a PKI certificate from Vault |
| **Native Kubernetes** | | |
| `Pod` | v1 | Smallest deployable unit: containers sharing storage and network |
| `Namespace` | v1 | Virtual cluster boundary scoping names and quotas |
| `Deployment` | apps/v1 | Rolling-managed set of identical pods |
| `Job` | batch/v1 | Runs pods to completion, retries until successful |
| `CronJob` | batch/v1 | Runs Jobs on a cron schedule |
| `PodDisruptionBudget` | policy/v1 | How many replicas may be down during voluntary disruptions |
| `LimitRange` | v1 | Default/min/max resource constraints per object in a namespace |
| `ConfigMap` | v1 | Non-confidential configuration data for pods to consume |
| `Secret` | v1 | Sensitive data (base64) consumed by pods |
| `ServiceAccount` | v1 | Identity pods use when talking to the API server |
| `PersistentVolume` | v1 | Cluster-wide storage resource provisioned by an admin |
| `PersistentVolumeClaim` | v1 | A user's request for storage from a PersistentVolume |
| `Role` | rbac.authorization.k8s.io/v1 | Namespaced RBAC permission rules |
| `ClusterRole` | rbac.authorization.k8s.io/v1 | Cluster-wide RBAC permission rules |
| `RoleBinding` | rbac.authorization.k8s.io/v1 | Grants a Role/ClusterRole to subjects in a namespace |
| `ClusterRoleBinding` | rbac.authorization.k8s.io/v1 | Grants a ClusterRole cluster-wide to subjects |
| `Ingress` | networking.k8s.io/v1 | HTTP(S) routing from outside the cluster to services |
| `NetworkPolicy` | networking.k8s.io/v1 | Allowed network traffic flows for pods |
| `StorageClass` | storage.k8s.io/v1 | Parameters for dynamically provisioned PersistentVolumes |
| `MutatingWebhookConfiguration` | admissionregistration.k8s.io/v1 | Registers mutating admission webhooks |
| `ValidatingWebhookConfiguration` | admissionregistration.k8s.io/v1 | Registers validating admission webhooks |
| `ValidatingAdmissionPolicy` | admissionregistration.k8s.io/v1 | Cluster-wide in-tree policy: CEL validations on admission requests |
| `ResourceQuota` | v1 | Hard limits on aggregate resource consumption per namespace |
| `PriorityClass` | scheduling.k8s.io/v1 | Maps a priority value to a class name for pod scheduling |
| `IngressClass` | networking.k8s.io/v1 | The class of controller implementing an Ingress |
| `RuntimeClass` | node.k8s.io/v1 | Selects the container runtime configuration for a pod |
| `Service` | v1 | Stable virtual IP/DNS exposing a set of pods |
| `Endpoints` | v1 | Legacy addresses backing a Service (superseded by EndpointSlice) |
| `EndpointSlice` | discovery.k8s.io/v1 | Scalable list of network endpoints backing a Service |
| `Lease` | coordination.k8s.io/v1 | Heartbeat/lock object for leader election and node lifecycle |
| `APIService` | apiregistration.k8s.io/v1 | Registers an aggregated API server under a group/version |
| `CSIDriver` | storage.k8s.io/v1 | Cluster-wide registration of a CSI driver and its capabilities |
| `CSINode` | storage.k8s.io/v1 | Per-node CSI driver topology information |
| `VolumeAttachment` | storage.k8s.io/v1 | Attaches a volume to a node via a CSI driver |
| `HorizontalPodAutoscaler` | autoscaling/v2 | Automatically scales a workload from observed metrics |
| `ResourceClaim` | resource.k8s.io/v1beta1 | A workload's request for devices from the driver-managed DRA pool |
| `ResourceClaimTemplate` | resource.k8s.io/v1beta1 | Stamp for per-pod ResourceClaims in a workload |
| `ResourceSlice` | resource.k8s.io/v1beta1 | Publishes a driver's device inventory to the scheduler |
| `DeviceClass` | resource.k8s.io/v1beta1 | Admin-curated selection/overrides of device drivers a claim may use |
| `StorageVersionMigration` | storagemigration.k8s.io/v1alpha1 | Drives migration of stored objects to the latest storage version |
| `MutatingAdmissionPolicy` | admissionregistration.k8s.io/v1alpha1 | Cluster-wide CEL mutations on admission requests (alpha, in-tree) |
| `MutatingAdmissionPolicyBinding` | admissionregistration.k8s.io/v1alpha1 | Binds a MutatingAdmissionPolicy to matching resources (alpha) |
| **Gateway API** | | |
| `GatewayClass` | gateway.networking.k8s.io/v1 | The class of controller implementing a Gateway |
| `Gateway` | gateway.networking.k8s.io/v1 | An instance of a traffic-routing infrastructure |
| `HTTPRoute` | gateway.networking.k8s.io/v1 | HTTP request routing rules for a Gateway |
| `GRPCRoute` | gateway.networking.k8s.io/v1 | gRPC request routing rules for a Gateway |
| `ReferenceGrant` | gateway.networking.k8s.io/v1beta1 | Allows cross-namespace references between Gateway API resources |
| **Capsule** (multi-tenant Kubernetes) | | |
| `Tenant` | capsule.clastix.io/v1beta2 | An isolated tenant: namespaces, quotas, RBAC and policies |
| `CapsuleConfiguration` | capsule.clastix.io/v1beta2 | Global operator configuration for Capsule |
| `TenantResource` | capsule.clastix.io/v1beta2 | Propagates a resource into every namespace of a Tenant |
| `GlobalTenantResource` | capsule.clastix.io/v1beta2 | Propagates a resource into all Tenants cluster-wide |
| `CustomQuota` | capsule.clastix.io/v1beta2 | Extends Tenant quotas with operator-specific limits |
| `GlobalCustomQuota` | capsule.clastix.io/v1beta2 | Cluster-wide defaults for operator-specific Tenant limits |
| `ResourcePool` | capsule.clastix.io/v1beta2 | Shared pool of resources allocated across Tenants |
| `ResourcePoolClaim` | capsule.clastix.io/v1beta2 | A Tenant's claim on a ResourcePool |
| `QuantityLedger` | capsule.clastix.io/v1beta2 | Bookkeeping of resource usage against ResourcePools |
| `GlobalResourceQuota` | capsule.clastix.io/v1beta2 | Cluster-wide defaults for Tenant resource quotas |
| `TenantOwner` | capsule.clastix.io/v1beta2 | Marks a user or group as owner of a Tenant |
| `RuleStatus` | capsule.clastix.io/v1beta2 | Status of enforced rules, for auditing tenant compliance |
| **KEDA** (event-driven autoscaler) | | |
| `ScaledObject` | keda.sh/v1alpha1 | Auto-scaling rules for a Deployment or StatefulSet driven by event sources |
| `ScaledJob` | keda.sh/v1alpha1 | Runs Jobs driven by event sources (queue-based batch workloads) |
| `TriggerAuthentication` | keda.sh/v1alpha1 | Credentials and secrets for a scaler's event source (namespace-scoped) |
| `ClusterTriggerAuthentication` | keda.sh/v1alpha1 | Cluster-wide credentials for a scaler's event source |
| `CloudEventSource` | eventing.keda.sh/v1alpha1 | Publishes KEDA scaling events as CloudEvents to a destination |
| `ClusterCloudEventSource` | eventing.keda.sh/v1alpha1 | Cluster-wide CloudEvents destination for KEDA scaling events |
| **cert-manager** | | |
| `Certificate` | cert-manager.io/v1 | Requests and renews an X.509 certificate from an Issuer |
| `Issuer` | cert-manager.io/v1 | A namespace-scoped X.509 issuer (CA, ACME, self-signed, …) |
| `ClusterIssuer` | cert-manager.io/v1 | A cluster-wide X.509 issuer (CA, ACME, self-signed, …) |
| `CertificateRequest` | cert-manager.io/v1 | The resource sent to an Issuer to obtain a signed certificate |
| `Challenge` | acme.cert-manager.io/v1 | Resolves an ACME challenge authorization for a domain |
| `Order` | acme.cert-manager.io/v1 | Tracks an ACME order and its challenges for a certificate |
| **ArgoCD** | | |
| `Application` | argoproj.io/v1alpha1 | GitOps deployment of an app from a source repo into a destination |
| `ApplicationSet` | argoproj.io/v1alpha1 | Template generating Applications across a matrix of parameters |
| `AppProject` | argoproj.io/v1alpha1 | Logical grouping of Applications: repos, clusters and RBAC |
| `ArgoCD` | argoproj.io/v1beta1 | Argo CD server installation managed by the argocd-operator |
| `ArgoCDExport` | argoproj.io/v1alpha1 | Backup export of an ArgoCD custom resource |
| `NamespaceManagement` | argoproj.io/v1beta1 | Operator-managed namespace for an Application destination |
| `NotificationsConfiguration` | argoproj.io/v1alpha1 | Notification templates and triggers for the notifications controller |
| `ImageUpdater` | argocd-image-updater.argoproj.io/v1alpha1 | Argo CD image-updater controller configuration |
| **Argo Rollouts** | | |
| `Rollout` | argoproj.io/v1alpha1 | Progressive delivery: canary or blue-green replacement for a Deployment |
| `AnalysisRun` | argoproj.io/v1alpha1 | One execution of an AnalysisTemplate's metric queries |
| `AnalysisTemplate` | argoproj.io/v1alpha1 | Reusable metric queries that gate a rollout |
| `ClusterAnalysisTemplate` | argoproj.io/v1alpha1 | Cluster-wide reusable metric queries for rollouts |
| `Experiment` | argoproj.io/v1alpha1 | Runs template replicas for a limited time (A/B testing steps) |
| `RolloutPlugin` | argoproj.io/v1alpha1 | Traffic-routing plugin script referenced by a Rollout |
| **Kyverno** | | |
| `ClusterPolicy` | kyverno.io/v1 | Cluster-wide validating/mutating/generating policy rule set |
| `Policy` | kyverno.io/v1 | Namespaced validating/mutating/generating policy rule set |
| `CleanupPolicy` | kyverno.io/v2 | Namespaced scheduled deletion of matching resources |
| `ClusterCleanupPolicy` | kyverno.io/v2 | Cluster-wide scheduled deletion of matching resources |
| `PolicyException` | kyverno.io/v2 | Exempts matching resources from named policies |
| `GlobalContextEntry` | kyverno.io/v2beta1 | Cluster-wide external data (API call or image registry) for rules |
| `UpdateRequest` | kyverno.io/v2 | Internal object tracking generate/mutate rule application |
| `ValidatingPolicy` | policies.kyverno.io/v1beta1 | CEL validating admission rule (declarative policy API) |
| `NamespacedValidatingPolicy` | policies.kyverno.io/v1beta1 | Namespaced CEL validating admission rule |
| `MutatingPolicy` | policies.kyverno.io/v1beta1 | CEL mutating admission rule (declarative policy API) |
| `NamespacedMutatingPolicy` | policies.kyverno.io/v1beta1 | Namespaced CEL mutating admission rule |
| `GeneratingPolicy` | policies.kyverno.io/v1beta1 | CEL rule that generates companion resources |
| `NamespacedGeneratingPolicy` | policies.kyverno.io/v1beta1 | Namespaced CEL rule that generates companion resources |
| `DeletingPolicy` | policies.kyverno.io/v1beta1 | CEL rule that deletes matching resources |
| `NamespacedDeletingPolicy` | policies.kyverno.io/v1beta1 | Namespaced CEL rule that deletes matching resources |
| `ImageValidatingPolicy` | policies.kyverno.io/v1beta1 | CEL rule verifying container images (attestations, signatures) |
| `NamespacedImageValidatingPolicy` | policies.kyverno.io/v1beta1 | Namespaced CEL rule verifying container images |
| `PolicyException` | policies.kyverno.io/v1beta1 | Exempts resources from policies (declarative policy API) |
| `PolicyReport` | wgpolicyk8s.io/v1alpha2 | Per-namespace policy compliance results (wgpolicyk8s.io) |
| `ClusterPolicyReport` | wgpolicyk8s.io/v1alpha2 | Cluster-wide policy compliance results (wgpolicyk8s.io) |
| `EphemeralReport` | reports.kyverno.io/v1 | Short-lived results of one policy evaluation |
| `ClusterEphemeralReport` | reports.kyverno.io/v1 | Cluster-wide short-lived results of one policy evaluation |
| **Prometheus Operator** | | |
| `Prometheus` | monitoring.coreos.com/v1 | Runs a highly available Prometheus server with its scrapes |
| `Alertmanager` | monitoring.coreos.com/v1 | Runs a highly available Alertmanager cluster for alert routing |
| `PrometheusRule` | monitoring.coreos.com/v1 | Alerting and recording rules for Prometheus |
| `ServiceMonitor` | monitoring.coreos.com/v1 | Scrapes Services matching label selectors for Prometheus |
| `PodMonitor` | monitoring.coreos.com/v1 | Scrapes pods matching label selectors for Prometheus |
| `Probe` | monitoring.coreos.com/v1 | Blackbox probes of static targets through the exporter |
| `ThanosRuler` | monitoring.coreos.com/v1 | Runs a Thanos Ruler evaluating recording and alerting rules |
| `ScrapeConfig` | monitoring.coreos.com/v1alpha1 | Extra scrape_config entries for a Prometheus |
| `PrometheusAgent` | monitoring.coreos.com/v1alpha1 | Agent-mode Prometheus: remote-write only, no local storage |
| `AlertmanagerConfig` | monitoring.coreos.com/v1alpha1 | Namespaced alert routing rules merged into an Alertmanager |
| **Jaeger** | | |
| `Jaeger` | jaegertracing.io/v1 | Jaeger tracing deployment (allInOne, production or sidecar) |
| **Velero** | | |
| `Backup` | velero.io/v1 | Point-in-time backup of the selected Kubernetes resources |
| `Restore` | velero.io/v1 | Restores backed-up resources into the cluster |
| `Schedule` | velero.io/v1 | Cron schedule creating recurring Backups |
| `BackupStorageLocation` | velero.io/v1 | Where backups and snapshots are persisted (S3, Azure, GCP…) |
| `VolumeSnapshotLocation` | velero.io/v1 | Where volume snapshots are created |
| `BackupRepository` | velero.io/v1 | Storage repository for pod volume backups |
| `DeleteBackupRequest` | velero.io/v1 | Requests deletion of a backup and its snapshots |
| `DownloadRequest` | velero.io/v1 | Requests a downloadable backup artifact URL |
| `PodVolumeBackup` | velero.io/v1 | Backs up a pod volume into the backup repository |
| `PodVolumeRestore` | velero.io/v1 | Restores a pod volume from the backup repository |
| `ServerStatusRequest` | velero.io/v1 | Probes the Velero server for its plugin status |
| `DataUpload` | velero.io/v2alpha1 | Internal request moving backup data to a repository |
| `DataDownload` | velero.io/v2alpha1 | Internal request moving restore data from a repository |

| **Rook Ceph** | | |
| `CephCluster` | ceph.rook.io/v1 | A Ceph cluster: mons, mgrs, OSDs and its storage |
| `CephBlockPool` | ceph.rook.io/v1 | Replicated or erasure-coded Ceph RBD pool |
| `CephBlockPoolRadosNamespace` | ceph.rook.io/v1 | Rados namespace slice of a CephBlockPool |
| `CephFilesystem` | ceph.rook.io/v1 | CephFS file system with its data and metadata pools |
| `CephFilesystemMirror` | ceph.rook.io/v1 | Mirrors a CephFS to a remote Ceph cluster |
| `CephFilesystemSubVolumeGroup` | ceph.rook.io/v1 | SubVolume group of a CephFS file system |
| `CephNFS` | ceph.rook.io/v1 | NFS-Ganesha server exporting CephFS volumes |
| `CephNVMeOFGateway` | ceph.rook.io/v1 | NVMe-oF gateway onto a Ceph RBD pool |
| `CephObjectStore` | ceph.rook.io/v1 | Ceph RGW object store with its pools |
| `CephObjectStoreUser` | ceph.rook.io/v1 | RGW user credentials for a CephObjectStore |
| `CephObjectStoreAccount` | ceph.rook.io/v1 | RGW account bound to a CephObjectStore user |
| `CephObjectZone` | ceph.rook.io/v1 | Zone of a multisite Ceph object store |
| `CephObjectZoneGroup` | ceph.rook.io/v1 | Zone group of a multisite Ceph object store |
| `CephObjectRealm` | ceph.rook.io/v1 | Realm of a multisite Ceph object store |
| `CephRBDMirror` | ceph.rook.io/v1 | Mirrors RBD images to a remote Ceph cluster |
| `CephClient` | ceph.rook.io/v1 | Ceph credentials for a user or service account |
| `CephBucketNotification` | ceph.rook.io/v1 | S3-style notification when a bucket object changes |
| `CephBucketTopic` | ceph.rook.io/v1 | Topic endpoint delivering CephBucketNotifications |
| `CephCOSIDriver` | ceph.rook.io/v1 | COSI driver sidecar serving object bucket claims |
| `ObjectBucketClaim` | objectbucket.io/v1alpha1 | Provisions and claims an object bucket (S3-style) |
| `ObjectBucket` | objectbucket.io/v1alpha1 | Provisioned object bucket bound to a claim |

| **Elastic (ECK)** | | |
| `Elasticsearch` | elasticsearch.k8s.elastic.co/v1 | Elasticsearch cluster with its node sets and storage |
| `Kibana` | kibana.k8s.elastic.co/v1 | Kibana instance connected to an Elasticsearch |
| `Agent` | agent.k8s.elastic.co/v1alpha1 | Elastic Agent fleet shipping data to the stack |
| `ApmServer` | apm.k8s.elastic.co/v1 | APM server receiving traces from instrumented apps |
| `Beat` | beat.k8s.elastic.co/v1beta1 | Beat shipper (Filebeat, Metricbeat…) harvesting data |
| `Logstash` | logstash.k8s.elastic.co/v1alpha1 | Logstash pipeline ingesting and transforming data |
| `EnterpriseSearch` | enterprisesearch.k8s.elastic.co/v1 | Elastic Enterprise Search (end-of-life 2024, listed for reference) |
| `ElasticMapsServer` | maps.k8s.elastic.co/v1alpha1 | Elastic Maps Server rendering map layers |
| `ElasticsearchAutoscaler` | autoscaling.k8s.elastic.co/v1alpha1 | Autoscaling policy for an Elasticsearch node set |
| `StackConfigPolicy` | stackconfigpolicy.k8s.elastic.co/v1alpha1 | Secure default settings applied across the stack |
| `PackageRegistry` | packageregistry.k8s.elastic.co/v1alpha1 | Elastic Package Registry serving integration packages |
| `AutoOpsAgentPolicy` | autoops.k8s.elastic.co/v1alpha1 | AutoOps policy enforced through an Elastic Agent |

| **Grafana Operator** | | |
| `Grafana` | grafana.integreatly.org/v1beta1 | Grafana instance deployed and managed by the operator |
| `GrafanaDashboard` | grafana.integreatly.org/v1beta1 | Dashboard JSON imported into a Grafana |
| `GrafanaDatasource` | grafana.integreatly.org/v1beta1 | Data source (Prometheus, Loki…) imported into Grafana |
| `GrafanaAlertRuleGroup` | grafana.integreatly.org/v1beta1 | Alert rule group with its evaluated expressions |
| `GrafanaContactPoint` | grafana.integreatly.org/v1beta1 | Notification receiver for fired alerts |
| `GrafanaFolder` | grafana.integreatly.org/v1beta1 | Dashboard folder created in a Grafana |
| `GrafanaLibraryPanel` | grafana.integreatly.org/v1beta1 | Reusable panel imported into Grafana |
| `GrafanaManifest` | grafana.integreatly.org/v1beta1 | Raw Grafana resource applied through the operator |
| `GrafanaMuteTiming` | grafana.integreatly.org/v1beta1 | Interval during which notifications are muted |
| `GrafanaNotificationPolicy` | grafana.integreatly.org/v1beta1 | Root notification routing policy |
| `GrafanaNotificationPolicyRoute` | grafana.integreatly.org/v1beta1 | Nested route in the notification policy tree |
| `GrafanaNotificationTemplate` | grafana.integreatly.org/v1beta1 | Go template for notification message content |
| `GrafanaServiceAccount` | grafana.integreatly.org/v1beta1 | Grafana service account with its tokens |
| `GrafanaSilence` | grafana.integreatly.org/v1beta1 | Silences alerts matching labels for a period |

| **Loki Operator** | | |
| `LokiStack` | loki.grafana.com/v1 | Scalable Loki log aggregation with storage and ruler |
| `AlertingRule` | loki.grafana.com/v1 | Alerting rules evaluated by the Loki ruler |
| `RecordingRule` | loki.grafana.com/v1 | Recording rules producing new Loki metrics |
| `RulerConfig` | loki.grafana.com/v1 | External URL and tenant limits for rule evaluation |

| **OpenTelemetry** | | |
| `OpenTelemetryCollector` | opentelemetry.io/v1beta1 | OTel collector pipeline: receivers, processors, exporters |
| `TargetAllocator` | opentelemetry.io/v1alpha1 | Distributes scrape targets across collector shards |
| `OpAMPBridge` | opentelemetry.io/v1alpha1 | OpAMP bridge managing collectors remotely |

| **Cilium** | | |
| `CiliumNetworkPolicy` | cilium.io/v2 | L3/L4/L7 policy with identity-based rules |
| `CiliumClusterwideNetworkPolicy` | cilium.io/v2 | Cluster-wide identity-based network policy |
| `CiliumCIDRGroup` | cilium.io/v2 | Named CIDR set referenced by policies |
| `CiliumLocalRedirectPolicy` | cilium.io/v2 | Redirects local traffic to a frontend/backend |
| `CiliumEgressGatewayPolicy` | cilium.io/v2 | Routes egress traffic through a gateway node |
| `CiliumLoadBalancerIPPool` | cilium.io/v2 | IP pool Service load balancers allocate from |
| `CiliumBGPAdvertisement` | cilium.io/v2 | BGP prefixes advertised by a peering policy |
| `CiliumBGPClusterConfig` | cilium.io/v2 | BGP peers and protocol options for the cluster |
| `CiliumBGPPeerConfig` | cilium.io/v2 | Per-peer BGP options (timers, auth, families) |
| `CiliumBGPNodeConfig` | cilium.io/v2 | Per-node BGP configuration (operator-managed) |
| `CiliumBGPNodeConfigOverride` | cilium.io/v2 | Node-specific overrides of the BGP configuration |
| `CiliumClusterwideEnvoyConfig` | cilium.io/v2 | Cluster-wide Envoy listeners and routes |
| `CiliumEnvoyConfig` | cilium.io/v2 | Namespaced Envoy listeners, routes and clusters |
| `CiliumNodeConfig` | cilium.io/v2 | Per-node Cilium configuration overrides |

The `ValidatingAdmissionPolicy` gets dedicated CEL support: its `expression`
/ `messageExpression` fields open a CEL editor with syntax highlighting, the
evaluation-context cheat-sheet (`object`, `oldObject`, `request`, `params`,
`variables`, `authorizer`…), and Tab-insertable snippets. The same context
appears in the documentation pane while a CEL field is selected.

All schemas are bundled into the binary — the tool works fully offline. Two
documentation sources feed it: the CRD OpenAPI schemas published by the
operators (CNPG, Vault, Gateway API, Capsule, KEDA, cert-manager, Argo CD,
Kyverno), and, for the native kinds,
the Kubernetes OpenAPI spec (`swagger.json`), which is extracted per-kind
with every `$ref` inlined (see `src/native.rs`). The parser follows each
CRD's `storage: true` version, so kinds like Capsule's `Tenant` correctly
parse at `v1beta2` even though their CRD lists `v1beta1` first. The
bank-vaults `Vault` CRD ships without field descriptions, so its tooltips
show types, structure and defaults; everything else is fully documented.

## How it works

1. **Pick a resource kind** from the sectioned startup menu (19 ecosystems:
   CloudNativePG, HashiCorp Vault, Native Kubernetes, Gateway API, Capsule,
   KEDA, cert-manager, ArgoCD, Argo Rollouts, Kyverno, Prometheus Operator,
   Jaeger, Velero, Rook Ceph, Elastic ECK, Grafana Operator, Loki Operator,
   OpenTelemetry, Cilium), or point the
   tool at an existing
   manifest (`crdforge edit my-db.yaml`) to edit what you already have —
   including multi-document files: every `---`-separated document opens,
   the last one lands in the editor, the rest queue in file order, and `g`
   writes them all back to the same file in the original order.
2. **Browse the spec as a tree** — every directive is expandable, and the
   right-hand pane is a live tooltip for the selected item: what it does, its
   type, whether it is **required or optional**, its default, any documented
   pattern, and *all available options* — enum values, or the complete list of
   child options (each labeled required/optional, at every nesting level).
3. **Fill in what you need** — `Enter` opens the right editor for the field's
   type (text with pattern validation, integer, boolean, enum picker, map
   editor for `labels`/`postgresql.parameters`, list editor for arrays, and
   in-tree add/delete for arrays of objects like `env` and
   `externalClusters`). Anything you don't set is simply omitted from the
   manifest. Long values — a ConfigMap `data` entry, a script, an env file —
   can span several lines: type `|` as the very first character of a value
   and the editor switches to block mode (details below).
4. **Press `g`** to review the YAML, see required-field warnings, toggle
   documentation comments on or off (`c`), choose the output path, and write
   the file. When editing, the default output is the file you started from.

**Multiple documents in one file.** Press `o` at any point to queue the
current resource and start another; the menu title shows how many documents
are queued, the live render pane shows *all* of them, and `g` writes them
into a single file separated by YAML `---` document markers (default name
`manifest.yaml`). Required-field warnings are prefixed per document (`doc 2:
spec is required`). Press `s` to switch between open documents — a picker
lists every queued one plus the document being edited, and switching swaps
them in place so the output order is exactly what the picker shows.
`crdforge edit` on a multi-document file arrives at the same place from the
other direction: each document of the file opens (the last as the one being
edited, the rest queued in file order), and since the imported file is the
default output path, `g` writes every document back to it unchanged in
order. A document in the file whose kind isn't bundled is reported by
position and refuses the whole load — nothing is silently dropped.

**Help pane modes.** Press `v` to cycle the right-hand pane:

- **help** — the default documentation pane beside the tree.
- **render** — a live YAML preview of everything you've entered (and every
  queued document), updated as you type. Press `Tab` to move focus into it
  and scroll with `↑` `↓` `PgUp` `PgDn`; `Tab`/`Esc` returns to the tree.
- **hover** — the tree takes the full width and the documentation floats in
  a popup next to the selected row.
- **off** — no pane at all; the tree gets the whole screen.

**Multi-line (block) values.** In any value editor — the text modal or the
map/list editor's value stage — type `|` as the first character and the
input becomes a scrollable block:

- `Enter` starts a new line (instead of saving), `↑` `↓` move between
  lines, and **`Tab` saves** the whole block. `Esc` cancels.
- The value is emitted as a YAML block scalar, so newlines survive the
  round trip:

  ```yaml
  data:
    env.production: |-
      ADMIN_PASS=ADMIN
      ADMIN_USERNAME
  ```

  (a trailing newline switches the marker to `|`).
- Editing an existing value that already contains newlines reopens
  directly in block mode; clearing the block with backspaces and pressing
  `Tab` unsets the field. Tree rows show a `⏎` marker in place of each
  newline in the preview.
- Works the same in `crdforge edit`: imported block scalars parse into
  multi-line strings, re-edit in block mode, and are written back as block
  scalars.

## kubectl command builder

The menu also carries a **kubectl command builder** (search `kubectl` or
pick it from the section list): instead of remembering flags, it asks what
you want to do, one question at a time, and assembles the exact command —
visible, copyable, and runnable.

1. **Action** — get, describe, logs, exec, apply, delete, edit, top,
   port-forward, scale, rollout status/restart/history, patch, or a free
   `custom` tail.
2. **Kind and name** — static kind lists per action (with an `other…`
   free-text row for anything else), then the resource name. Empty names
   are allowed exactly where kubectl lists everything.
3. **Flags** — a per-action table (`-n`, `-o`, `-l`, `--watch`,
   `--sort-by`, `-c`, `-f` with `--dry-run`, `--replicas`, `-p` +
   `--type`, positional ports for port-forward…). Toggles flip with
   `Enter`, text and choice values open editors; `-A` suppresses `-n`.
   `apply` prefills `-f` with the manifest path you're already editing.
4. **exec** gets one more stage: the command that lands after `--`
   (`|` starts a multi-line block). Words stay separate argv elements, so
   `ls /data` runs `ls` — a quoted `sh -c '…'` payload stays one argument.
5. **Review** — the highlighted command, plus:

   - the **context it would run against**, straight from
     `kubectl config current-context`;
   - warnings for things kubectl would reject (delete with no name and no
     `--all`, exec with no command, port-forward with no ports, scale with
     no `--replicas`, apply with no `-f`…);
   - `c`/`Enter` **copies** the command to the clipboard (pbcopy →
     xclip → xsel), `r` **runs** it in your shell against that context —
     the TUI suspends, the command runs with your terminal attached
     (interactive `exec -it` included), and Enter returns; `e` jumps back
     to the flags, `q` returns to the menu.

**JSONPath helper.** Setting `-o` offers `jsonpath…`, which opens a helper
overlay: a cheat-sheet (`..x` recursion, `[*]`, `[?(@.k=="v")]` filters,
`{range .items[*]}…{end}` loops, `{"\t"}` tab literals) and ten insertable
templates — pod IP, name+IP table, restart counts, container images, node
conditions, requests/limits. `Enter`/`t` inserts the selected expression at
the cursor, the input stays fully editable, and the assembled command
emits `-o jsonpath='{…}'` with proper shell quoting.

Every input shows a dim live preview of the command so far, and `Esc`
always walks back one stage.

## Build

```bash
cargo build --release
# binary: target/release/crdforge
```

## Usage

```bash
./crdforge                          # pick a kind and answer questions
./crdforge edit path/to/manifest.yaml   # load, edit, and write back —
                                     # every document of a multi-doc file
```

| Key | Action |
|---|---|
| `↑` `↓` | move through the directive tree |
| `→` / `Enter` | expand a section, or open the editor for a field |
| `←` | collapse |
| `/` | search — on the menu: filter kinds (on any page); in the tree: type `.spec.instances` or a partial `instance`, `Enter` cycles matches |
| `n` | repeat the last search |
| `x` | unset a field |
| `d` | delete an array item |
| `c` | toggle documentation comments in the generated manifest |
| `v` | cycle the right-hand pane: help → live render → hover popup → off |
| `f` | toggle layout: full terminal ↔ centered boxes (menu, wizard; `f` still types in inputs) |
| `Tab` | focus the render pane (in render mode) to scroll it; `Tab`/`Esc` back |
| `o` | queue the current document and start another one in the same session |
| `s` | switch between open documents (works in the tree and at the menu) |
| `PgUp` `PgDn` | scroll the documentation pane (or the render pane when focused) |
| `g` | generate the manifest |
| `q` | quit |

Inside the field editors: `Enter` saves (empty input clears the field);
`\|` as the first character of a value enters multi-line block mode, where
`Enter` adds a line, `↑` `↓` move between lines and `Tab` saves the block;
`Esc` cancels. Enum pickers and list selections wrap around with `↑` `↓`.

Editing notes: only the editable fields are loaded (`apiVersion`/`kind` are
regenerated at emit time and the server-owned `status` is dropped); fields
that exist in your manifest but not in the bundled schema are preserved
verbatim in the output. Native kinds whose content sits at the root rather
than under `spec` (ConfigMap `data`, Role `rules`, RoleBinding
`subjects`/`roleRef`, …) are handled the same way. A `---`-separated
multi-document file loads every document — the last opens for editing and
the rest queue in file order, so `s` switches between them and `g` writes
the whole file back in the original order.

### Refreshing the bundled documentation

The schemas baked into the binary live in `src/bundled/`. To pick up newer
releases:

```bash
./crdforge refresh --out src/bundled
cargo build --release
```

This re-downloads every CRD schema plus the Kubernetes OpenAPI spec, and
re-extracts each registered native kind from it. Adding a CRD is a registry
entry in `src/schema/mod.rs` plus a file in `src/bundled/`; adding a native
kind is an entry in `src/native.rs`'s `NATIVE` list. New apiVersion prefixes
appear as their own menu sections via `schema::section`, and each section
carries its own accent color in the TUI. (Kinds from the file-based
component-config APIs — `apiserver.config.k8s.io/v1` and friends — are not
in the OpenAPI spec: they are never REST-served, so there is nothing to
extract; the registered native kinds are exactly what the spec publishes.)

## Layout

```
src/schema/   CRD OpenAPI → directive tree parser + bundled CNPG/Vault schemas
src/native.rs native-kind extraction from the Kubernetes OpenAPI spec (swagger.json)
src/import.rs matches every `---`-separated document of an existing manifest
              to a bundled schema for editing
src/tui/      ratatui sectioned menu, tree browser, search, field editors,
              kubectl command builder, renderer
src/emit.rs   YAML writer with optional documentation comments and block scalars
tests/        parser, emitter, importer, native extraction and validation tests ·
              kubectl_test.rs — command assembly, quoting and warnings ·
              smoke_multiline.py — pty-driven smoke test of the editors ·
              smoke_kubectl.py — menu sections, kubectl wizard, layout toggle ·
                the new ecosystem kinds opening through search ·
              smoke_edit.py — pty-driven smoke test of `edit` on multi-doc files
examples/     sample.rs (dump a demo manifest) · tree.rs (row layout per kind)
```
