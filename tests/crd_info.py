#!/usr/bin/env python3
"""Inspect the refreshed CRD files: group, kind, storage version."""
import os
import re
import sys

REFRESH = sys.argv[1] if len(sys.argv) > 1 else "/tmp/crd-refresh"
NEW = [
    "argoproj.io_applications.yaml",
    "argoproj.io_applicationsets.yaml",
    "argoproj.io_appprojects.yaml",
    "argoproj.io_argocds.yaml",
    "argoproj.io_argocdexports.yaml",
    "argoproj.io_namespacemanagements.yaml",
    "argoproj.io_notificationsconfigurations.yaml",
    "argocd-image-updater.argoproj.io_imageupdaters.yaml",
    "kyverno.io_clusterpolicies.yaml",
    "kyverno.io_policies.yaml",
    "kyverno.io_cleanuppolicies.yaml",
    "kyverno.io_clustercleanuppolicies.yaml",
    "kyverno.io_policyexceptions.yaml",
    "kyverno.io_globalcontextentries.yaml",
    "kyverno.io_updaterequests.yaml",
    "policies.kyverno.io_validatingpolicies.yaml",
    "policies.kyverno.io_namespacedvalidatingpolicies.yaml",
    "policies.kyverno.io_mutatingpolicies.yaml",
    "policies.kyverno.io_namespacedmutatingpolicies.yaml",
    "policies.kyverno.io_generatingpolicies.yaml",
    "policies.kyverno.io_namespacedgeneratingpolicies.yaml",
    "policies.kyverno.io_deletingpolicies.yaml",
    "policies.kyverno.io_namespaceddeletingpolicies.yaml",
    "policies.kyverno.io_imagevalidatingpolicies.yaml",
    "policies.kyverno.io_namespacedimagevalidatingpolicies.yaml",
    "policies.kyverno.io_policyexceptions.yaml",
    "wgpolicyk8s.io_policyreports.yaml",
    "wgpolicyk8s.io_clusterpolicyreports.yaml",
    "reports.kyverno.io_ephemeralreports.yaml",
    "reports.kyverno.io_clusterephemeralreports.yaml",
]

for name in NEW:
    path = os.path.join(REFRESH, name)
    if not os.path.exists(path):
        print(f"{name}: MISSING")
        continue
    src = open(path).read()
    group = re.search(r"^  group: (\S+)$", src, re.M)
    kind = re.search(r"^    kind: (\S+)$", src, re.M)
    # find `storage: true`, then the nearest `name: vX` above it
    lines = src.splitlines()
    storage = "?"
    versions = []
    for i, line in enumerate(lines):
        m = re.match(r"^\s*-?\s*name: (v[^\s]+)$", line)
        if m:
            versions.append(m.group(1))
        if re.match(r"^\s*storage: true$", line):
            for j in range(i - 1, -1, -1):
                pm = re.match(r"^\s*-?\s*name: (v[^\s]+)$", lines[j])
                if pm:
                    storage = pm.group(1)
                    break
            break
    desc = re.search(r"description: (.+)$", src)
    size = os.path.getsize(path)
    versions = sorted(set(versions))
    print(
        f"{name}  group={group.group(1) if group else '?'} "
        f"kind={kind.group(1) if kind else '?'} "
        f"storage={storage} "
        f"versions={','.join(versions)} "
        f"size={size}"
    )
    if desc:
        print(f"    desc: {desc.group(1)[:100]}")
