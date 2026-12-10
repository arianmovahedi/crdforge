# crdforge

An interactive terminal tool that scaffolds and edits **Kubernetes
custom-resource and core-object manifests by asking you questions** — with
every option, its documentation, defaults and allowed values parsed straight
from the published schemas.

The startup menu is a two-level drill-down grouped by apiVersion: pick an
ecosystem (**CloudNativePG**, **HashiCorp Vault**, **Native Kubernetes**,
**Gateway API**, **Capsule**, **KEDA**, **cert-manager**), then the kind — or
press `/` on any menu page to search kinds by name, blurb or apiVersion and
jump straight in (exact name matches rank first).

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

The `ValidatingAdmissionPolicy` gets dedicated CEL support: its `expression`
/ `messageExpression` fields open a CEL editor with syntax highlighting, the
evaluation-context cheat-sheet (`object`, `oldObject`, `request`, `params`,
`variables`, `authorizer`…), and Tab-insertable snippets. The same context
appears in the documentation pane while a CEL field is selected.

All schemas are bundled into the binary — the tool works fully offline. Two
documentation sources feed it: the CRD OpenAPI schemas published by the
operators (CNPG, Vault, Gateway API, Capsule), and, for the native kinds,
the Kubernetes OpenAPI spec (`swagger.json`), which is extracted per-kind
with every `$ref` inlined (see `src/native.rs`). The parser follows each
CRD's `storage: true` version, so kinds like Capsule's `Tenant` correctly
parse at `v1beta2` even though their CRD lists `v1beta1` first. The
bank-vaults `Vault` CRD ships without field descriptions, so its tooltips
show types, structure and defaults; everything else is fully documented.

## How it works

1. **Pick a resource kind** from the sectioned startup menu (CloudNativePG /
   HashiCorp Vault / Native Kubernetes / Gateway API / Capsule), or point the
   tool at an existing
   manifest (`crdforge edit my-db.yaml`) to edit what you already have.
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

## Build

```bash
cargo build --release
# binary: target/release/crdforge
```

## Usage

```bash
./crdforge                          # pick a kind and answer questions
./crdforge edit path/to/manifest.yaml   # load, edit, and write back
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
`subjects`/`roleRef`, …) are handled the same way.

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
carries its own accent color in the TUI.

## Layout

```
src/schema/   CRD OpenAPI → directive tree parser + bundled CNPG/Vault schemas
src/native.rs native-kind extraction from the Kubernetes OpenAPI spec (swagger.json)
src/import.rs matches an existing manifest to a bundled schema for editing
src/tui/      ratatui sectioned menu, tree browser, search, field editors, renderer
src/emit.rs   YAML writer with optional documentation comments and block scalars
tests/        parser, emitter, importer, native extraction and validation tests
examples/     sample.rs (dump a demo manifest) · tree.rs (row layout per kind)
scripts/      smoke_multiline.py — pty-driven smoke test of the editors
```
