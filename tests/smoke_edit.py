#!/usr/bin/env python3
"""Interactive smoke test: `crdforge edit <file>` with multi-document files.

Drives the release binary in a pty and asserts on the rendered screen:

 1. `crdforge edit multi.yaml` on a `---`-separated file (ConfigMap alpha +
    Secret beta) opens the browser on the LAST document and reports how
    many documents were loaded.
 2. `s` lists every document of the file — the queued ones and the one
    being edited — and Enter switches to the ConfigMap.
 3. `g` prefills the SAME file as the output path and previews both
    documents (joined by `---`); Enter writes them back in file order.
 4. The written file really contains both documents.
 5. A single-document file still opens alone, and `s` there explains there
    is nothing to switch.

Run:  python3 tests/smoke_edit.py
Exits 0 on success; on failure prints the last screen and exits 1.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from smoke_multiline import BIN, FAILURES, Tui, check  # noqa: E402

ENTER = "\r"
ESC = "\x1b"


def absent(tui, needle, label):
    check(tui, not tui.grid.has_text(needle), label,
          f"unexpectedly found {needle!r}")


MULTI_YAML = """apiVersion: v1
kind: ConfigMap
metadata:
  name: alpha
data:
  greeting: hello
---
apiVersion: v1
kind: Secret
metadata:
  name: beta
type: Opaque
"""

SINGLE_YAML = """apiVersion: v1
kind: ConfigMap
metadata:
  name: solo
data:
  key: value
"""


def main():
    if not os.path.exists(BIN):
        print(f"missing binary {BIN} — run: cargo build --release")
        return 1

    import tempfile
    tmpdir = tempfile.mkdtemp(prefix="crdforge-smoke-edit-")
    multi = os.path.join(tmpdir, "multi.yaml")
    single = os.path.join(tmpdir, "one.yaml")
    with open(multi, "w") as fh:
        fh.write(MULTI_YAML)
    with open(single, "w") as fh:
        fh.write(SINGLE_YAML)

    tui = Tui(cwd=tmpdir, args=["edit", "multi.yaml"])
    try:
        run_steps(tui)
    except Exception as e:  # noqa: BLE001 — dump the screen, then fail
        print(f"\nERROR: {e}")
        print("last screen:\n" + tui.grid.dump())
        return 1
    finally:
        tui.close()

    # ---- written-back file
    print("[4] written-back file keeps every document")
    body = open(multi).read()
    check(None, "kind: Secret" in body, "Secret document present")
    check(None, "kind: ConfigMap" in body, "ConfigMap document present")
    check(None, body.count("\n---") >= 1, "--- separator between documents")
    check(None, "name: alpha" in body and "name: beta" in body,
          "both metadata names preserved")
    ok = (body.index("kind: Secret") < body.index("kind: ConfigMap")
          if ("kind: Secret" in body and "kind: ConfigMap" in body) else False)
    check(None, ok, "documents written back in file order (Secret first after the switch)")

    # ---- single-document regression
    print("[5] single-document file opens alone")
    tui2 = Tui(cwd=tmpdir, args=["edit", "one.yaml"])
    try:
        tui2.wait_for("solo")
        check(tui2, tui2.grid.has_text("ConfigMap"),
              "single-doc file opens the ConfigMap")
        tui2.send("s")
        check(tui2, tui2.grid.has_text("only one document open"),
              "s explains there is nothing to switch")
        absent(tui2, "open documents", "no switcher for a single document")
    finally:
        tui2.close()

    if FAILURES:
        print(f"\nSMOKE FAILED ({len(FAILURES)}): {', '.join(FAILURES)}")
        return 1
    print("\nSMOKE OK — multi-document edit loads, switches and writes back every document")
    return 0


def run_steps(tui):
    print("[1] edit opens the last document, reports the count")
    if not tui.wait_for("loaded 2 documents"):
        raise RuntimeError("startup never reported the loaded documents")
    check(tui, tui.grid.has_text("Secret"), "browser opens on the Secret (last doc)")
    check(tui, tui.grid.has_text("s switches between them"),
          "footer tells how to switch documents")

    print("[2] s lists every document and Enter switches")
    tui.send("s")
    tui.drain(0.4)
    check(tui, tui.grid.has_text("open documents (2)"), "switcher shows both")
    check(tui, tui.grid.has_text("1. ConfigMap") and tui.grid.has_text("alpha"),
          "queued ConfigMap listed first")
    check(tui, tui.grid.has_text("2. Secret") and tui.grid.has_text("beta"),
          "the Secret is the one being edited")
    check(tui, tui.grid.has_text("· editing"), "current document is marked")
    tui.send(ENTER)                 # docs_sel starts at 0 → the ConfigMap
    tui.drain(0.6)
    check(tui, tui.grid.has_text("editing ConfigMap 'alpha'"),
          "Enter switches to the ConfigMap")
    absent(tui, "open documents (2)", "switcher closed after Enter")

    print("[3] g previews and writes back both documents")
    tui.send("g")
    tui.drain(0.6)
    check(tui, tui.grid.has_text("multi.yaml"),
          "default output path is the imported file")
    # documentation comments push the second document below the fold: hide
    # them to see the whole multi-document preview
    tui.send("c")
    tui.drain(0.4)
    check(tui, tui.grid.has_text("kind: Secret") and tui.grid.has_text("kind: ConfigMap"),
          "preview shows both documents")
    check(tui, tui.grid.has_text("---"), "documents joined by --- in the preview")
    tui.send(ENTER)                # write back to multi.yaml
    tui.wait_for("Manifest written")
    check(tui, tui.grid.has_text("Manifest written"), "done screen after write")


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
