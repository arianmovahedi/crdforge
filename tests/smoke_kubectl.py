#!/usr/bin/env python3
"""Interactive smoke test: the kubectl command builder and the menu sections.

Drives the release binary in a pty and asserts on the rendered screen:

 1. Startup menu: no "Native Configuration" section; the kubectl builder row
    is present; searching `kubectl` finds it and Enter opens the wizard.
 2. Wizard exec flow: action picker → exec, pods, name web-0, `-c sidecar`,
    `-it` default-on, Tab past flags, command `ls /data` → review shows
    `kubectl exec pods web-0 -c sidecar -it -- ls /data` plus the context
    line; `c` copies (pbcopy) and reports it; `e` jumps back to the flags.
 3. Wizard get flow: `-o jsonpath…` opens the helper; Enter inserts the pod
    IP template; Tab commits; review shows
    `kubectl get pods web-0 -o jsonpath='{.status.podIP}'`.
 4. Browser keys g/o/v on a real kind: g opens the generate screen, Esc
    returns, v cycles the pane modes, o queues the document and returns to
    the menu; footer feedback never lingers (any key dismisses it, and it
    expires on its own), and the new native kinds are reachable via search
    (`resourceclaim` opens ResourceClaim).
 5. Layout toggle `f`: menu and wizard fill the terminal by default; `f`
    centers them; `f` again restores — and `f` still types inside the
    wizard's text inputs.

Run:  python3 tests/smoke_kubectl.py
Exits 0 on success; on failure prints the last screen and exits 1.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from smoke_multiline import FAILURES, Grid, Tui, check  # noqa: E402

ESC = "\x1b"
ENTER = "\r"
TAB = "\t"
UP = "\x1b[A"
DOWN = "\x1b[B"


def absent(tui, needle, label):
    check(tui, not tui.grid.has_text(needle), label,
          f"unexpectedly found {needle!r}")


def main():
    from smoke_multiline import BIN
    if not os.path.exists(BIN):
        print(f"missing binary {BIN} — run: cargo build --release")
        return 1
    tui = Tui(cwd=os.path.join(os.path.dirname(BIN), ".."))
    try:
        return run_steps(tui)
    finally:
        tui.close()


def run_steps(tui):
    # ---------------------------------------------------- startup menu
    print("[1] startup menu: sections and the kubectl entry")
    tui.wait_for("crdforge")
    check(tui, tui.grid.has_text("kubectl command builder"), "kubectl builder row on the menu")
    check(tui, tui.grid.has_text("Native Kubernetes"), "Native Kubernetes section listed")
    absent(tui, "Native Configuration", "no Native Configuration section")
    check(tui, tui.grid.has_text("Argo Rollouts"), "Argo Rollouts section listed")
    # the section list scrolls: walk the selection down so the later
    # sections come into view (item 11 = Prometheus Operator, 12 = Jaeger,
    # 19 = Cilium)
    tui.send(DOWN * 11)
    check(tui, tui.grid.has_text("Prometheus Operator"), "Prometheus Operator section listed")
    tui.send(DOWN)
    check(tui, tui.grid.has_text("Jaeger"), "Jaeger section listed")
    tui.send(DOWN * 7)
    check(tui, tui.grid.has_text("Velero"), "Velero section listed")
    check(tui, tui.grid.has_text("Cilium"), "Cilium section listed (last row)")

    print("[2] search `kubectl` and open the wizard")
    tui.send("/")
    tui.send("kubectl")
    check(tui, tui.grid.has_text("interactively assemble kubectl commands"),
          "search finds the builder entry")
    tui.send(ENTER)
    check(tui, tui.grid.has_text("kubectl — what do you want to do?"),
          "Enter opens the action picker")

    # ---------------------------------------------------- exec flow
    print("[3] exec flow: pick exec, pods, name, -c, command")
    tui.send(DOWN * 3)          # get → describe → logs → exec
    check(tui, tui.grid.has_reversed("exec"), "exec row highlighted")
    tui.send(ENTER)
    check(tui, tui.grid.has_text("kubectl exec — which resource?"), "kind picker for exec")
    tui.send(ENTER)             # pods (preselected)
    check(tui, tui.grid.has_text("Resource name"), "name stage")
    tui.send("web-0")
    tui.send(ENTER)
    check(tui, tui.grid.has_text("Options — Enter: set"), "flags stage")
    tui.send(DOWN)              # -n → -c
    tui.send(ENTER)
    tui.send("sidecar")
    tui.send(ENTER)
    tui.send(DOWN)              # -c → -it
    check(tui, tui.grid.has_text("-it") and tui.grid.has_text("on"),
          "-it toggle is on by default")
    tui.send(UP)                 # back to -it row? (just move around)
    tui.send(TAB)                # past flags → exec command stage
    check(tui, tui.grid.has_text("Command — runs inside the pod"),
          "exec command stage after Tab")
    tui.send("ls /data")
    tui.send(ENTER)
    tui.wait_for("ready")
    check(tui,
          tui.grid.has_text("kubectl exec pods web-0 -c sidecar -it -- ls /data"),
          "review shows the assembled exec command")
    check(tui,
          tui.grid.has_text("runs against context")
          or tui.grid.has_text("kubectl not found on PATH"),
          "review shows the context (or its absence)")
    # copy: first shell-out (pbcopy on macOS)
    tui.send("c")
    check(tui, tui.grid.has_text("copied"), "c copies to the clipboard and reports it")
    # e jumps back to the flags
    tui.send("e")
    check(tui, tui.grid.has_text("Options — Enter: set"), "e returns to the flags")
    tui.send(ESC)                # flags → name
    check(tui, tui.grid.has_text("Resource name"), "Esc walks back one stage")
    # 'q' types in text stages (names contain the letter): walk back to a
    # picker first, where 'q' means "back to the menu"
    tui.send(ESC)                # name → kind
    tui.send(ESC)                # kind → action
    check(tui, tui.grid.has_text("kubectl — what do you want to do?"),
          "Esc chains back to the action picker")
    tui.send("q")
    check(tui, tui.grid.has_text("choose an ecosystem"), "q returns to the menu")

    # ---------------------------------------------------- get + jsonpath flow
    print("[4] get flow with the JSONPath helper")
    tui.send("/")
    tui.send("kubectl")
    tui.send(ENTER)              # wizard again, action picker
    tui.send(ENTER)              # get (first row)
    check(tui, tui.grid.has_text("kubectl get — which resource?"), "kind picker for get")
    tui.send(ENTER)              # pods
    tui.send("web-0")
    tui.send(ENTER)
    check(tui, tui.grid.has_text("Options — Enter: set"), "get flags stage")
    tui.send(DOWN)               # -n → -A
    tui.send(DOWN)               # -A → -o
    tui.send(ENTER)              # open the -o enum
    check(tui, tui.grid.has_text("yaml") and tui.grid.has_text("jsonpath…"),
          "-o format picker lists jsonpath…")
    tui.send(DOWN * 4)           # yaml→json→wide→name→jsonpath…
    tui.send(ENTER)
    check(tui, tui.grid.has_text("pick or type an expression"), "JSONPath helper overlay")
    check(tui, tui.grid.has_text("{.status.podIP}"), "pod IP template listed")
    tui.send(ENTER)              # insert template 0
    tui.send(TAB)                # commit
    tui.send(TAB)                # past flags → extra args
    check(tui, tui.grid.has_text("Extra arguments"), "extra-args stage")
    tui.send(ENTER)              # empty skips → review
    tui.wait_for("ready")
    check(tui,
          tui.grid.has_text("kubectl get pods web-0 -o jsonpath='{.status.podIP}'"),
          "review shows the jsonpath command")
    tui.send("q")

    # ---------------------------------------------------- new operator kinds
    print("[5] the Prometheus Operator and Jaeger kinds open")
    tui.send("/")
    tui.send("servicemonitor")
    tui.send(ENTER)
    tui.wait_for("monitoring.coreos.com")
    check(tui, tui.grid.has_text("ServiceMonitor") and tui.grid.has_text("monitoring.coreos.com/v1"),
          "ServiceMonitor browser opens at monitoring.coreos.com/v1")
    tui.send("o")                 # queue it, back to the menu
    tui.send("/")
    tui.send("jaeger")
    tui.send(ENTER)
    tui.wait_for("jaegertracing.io")
    check(tui, tui.grid.has_text("Jaeger") and tui.grid.has_text("jaegertracing.io/v1"),
          "Jaeger browser opens at jaegertracing.io/v1")
    tui.send("o")                 # queue it too, back to the menu
    tui.send("/")
    tui.send("resourceclaim")
    tui.send(ENTER)
    tui.wait_for("configuration")
    check(tui, tui.grid.has_text("ResourceClaim") and tui.grid.has_text("resource.k8s.io/v1beta1"),
          "ResourceClaim browser opens at resource.k8s.io/v1beta1")

    # ---------------------------------------------------- browser keys g / o / v
    print("[6] browser keys on a real kind")
    tui.send("g")
    check(tui, tui.grid.has_text("Output file"), "g opens the generate screen")
    tui.send(ESC)
    check(tui, tui.grid.has_text("configuration"), "Esc returns to the browser")
    tui.send("v")
    check(tui, tui.grid.has_text("view: live YAML render"), "v cycles to the render pane")
    tui.send("v")
    check(tui, tui.grid.has_text("view: help floats"), "v cycles to hover mode")
    tui.send("v")
    check(tui, tui.grid.has_text("view: documentation hidden"), "v cycles to off")
    tui.send("v")
    check(tui, tui.grid.has_text("view: documentation pane"), "v cycles back to help")
    # ---- transient footer feedback: never lingers over the hint line
    tui.send(UP)                 # any key dismisses the message
    check(tui, tui.grid.has_text("↑↓ move · Enter edit")
          and not tui.grid.has_text("view: documentation pane"),
          "next key dismisses the footer message, hint line returns")
    tui.send("c")
    check(tui, tui.grid.has_text("documentation comments: OFF"),
          "c shows its feedback in place of the hint")
    tui.drain(4.5)               # outlive the 3-second message lifetime
    check(tui, not tui.grid.has_text("documentation comments:")
          and tui.grid.has_text("↑↓ move · Enter edit"),
          "feedback expires on its own, hint line returns")
    tui.send("o")
    check(tui, tui.grid.has_text("choose an ecosystem"), "o queues the document, returns to the menu")

    # ---------------------------------------------------- the new operators
    print("[6b] new ecosystems: Rollout and LokiStack open through search")
    tui.send("/")
    tui.send("rollout")
    check(tui, tui.grid.has_text("Argo Rollouts"),
          "search results tag Rollout kinds as Argo Rollouts (not ArgoCD)")
    tui.send(ENTER)
    tui.wait_for("argoproj.io/v1alpha1")
    check(tui, tui.grid.has_text("Rollout") and tui.grid.has_text("argoproj.io/v1alpha1"),
          "Rollout browser opens at argoproj.io/v1alpha1")
    tui.send("o")                 # queue it, back to the menu
    tui.send("/")
    tui.send("lokistack")
    tui.send(ENTER)
    tui.wait_for("loki.grafana.com/v1")
    check(tui, tui.grid.has_text("LokiStack") and tui.grid.has_text("loki.grafana.com/v1"),
          "LokiStack browser opens at loki.grafana.com/v1")
    tui.send("o")                 # queue it too, back to the menu

    # ---------------------------------------------------- layout toggle (f)
    print("[7] layout toggle f: full terminal / centered")

    def box_left():
        for line in tui.grid.text_lines():
            s = line.rstrip()
            if "╭" in s:
                return s.index("╭")
        return -1

    check(tui, box_left() == 0, "menu fills the terminal by default (box at col 0)")
    tui.send("f")
    check(tui, box_left() >= 8, "f centers the menu box")
    tui.send("f")
    check(tui, box_left() == 0, "f toggles back to full width")
    # the wizard honors the toggle, and f must still type in text inputs
    tui.send("/")
    tui.send("kubectl")
    tui.send(ENTER)
    check(tui, box_left() == 0, "wizard fills the terminal in full mode")
    tui.send("f")
    check(tui, box_left() >= 8, "f centers the wizard")
    tui.send("f")
    check(tui, box_left() == 0, "f toggles the wizard back to full width")
    tui.send(ENTER)              # get → kind picker
    tui.send(ENTER)              # pods → name stage
    tui.send("fanout")           # types f… must land in the input, not toggle
    check(tui, tui.grid.has_text("fanout"), "f types into text inputs")
    tui.send(ESC)                # name → kind
    tui.send(ESC)                # kind → action
    tui.send("q")                # wizard → menu

    if FAILURES:
        print(f"\nSMOKE FAILED ({len(FAILURES)}): {', '.join(FAILURES)}")
        print("last screen:\n" + tui.grid.dump())
        return 1
    print("\nSMOKE OK — menu sections, kubectl wizard (exec + jsonpath), "
          "new native kinds and browser keys all verified")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
