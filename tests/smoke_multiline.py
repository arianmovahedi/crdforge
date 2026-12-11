#!/usr/bin/env python3
"""Interactive smoke test: multi-line (block) value editing in the crdforge TUI.

Drives the release binary in a pty and asserts on the rendered screen:

 1. ConfigMap → data (map editor): `a` → key `env.production` → value entered
    in block mode (`|` on an empty input): Enter adds lines, ↑/↓ move, Tab
    commits. The item shows with ⏎ markers, `e` reopens it in block mode.
 2. The live render pane (`v`) shows the value as a YAML block scalar.
 3. Enum picker wraps around (Up from the first item lands on the last).
 4. A plain text field also accepts block mode; reopening a multi-line value
    starts in block mode; clearing it removes the field.
 5. Generate writes the manifest with the block scalar, `immutable: false`,
    and the metadata name.

Run:  python3 tests/smoke_multiline.py
Exits 0 on success; on failure prints the last screen and exits 1.
"""

import codecs
import fcntl
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "target", "release", "crdforge")
COLS, ROWS = 120, 40

ESC = "\x1b"
ENTER = "\r"
TAB = "\t"
BACKSPACE = "\x7f"
UP = "\x1b[A"
DOWN = "\x1b[B"


# ------------------------------------------------------------------ terminal grid

class Grid:
    """Accumulates terminal output into a cell grid, tracking reverse video.

    Enough of a VT100 to follow ratatui's output: cursor positioning (CUP and
    the relative moves), SGR reverse video, and the erase codes.
    """

    def __init__(self, cols, rows):
        self.cols, self.rows = cols, rows
        self.chars = [[" "] * cols for _ in range(rows)]
        self.rev = [[False] * cols for _ in range(rows)]
        self.x = self.y = 0
        self.reverse = False
        self.decoder = codecs.getincrementaldecoder("utf-8")("replace")
        self.csi = re.compile(r"\x1b\[([0-9;?<>=]*)([A-Za-z@`])")
        # a CSI sequence split across read() chunks, waiting for its tail
        self.tail = ""

    def feed(self, data: bytes):
        text = self.decoder.decode(data)
        if self.tail:
            text = self.tail + text
            self.tail = ""
        i = 0
        n = len(text)
        while i < n:
            ch = text[i]
            if ch == "\x1b":
                m = self.csi.match(text, i)
                if m:
                    self._csi(m.group(1), m.group(2))
                    i = m.end()
                    continue
                if i + 1 < n and text[i + 1] != "[":
                    # two-byte escape (charset selection and friends): skip
                    i += 2
                    continue
                # `ESC [` with no final byte yet — the sequence is split
                # across chunk boundaries; keep it for the next feed()
                break
            if ch == "\r":
                self.x = 0
            elif ch == "\n":
                self.y = min(self.y + 1, self.rows - 1)
            elif ch == "\b":
                self.x = max(self.x - 1, 0)
            else:
                self._put(ch)
            i += 1
        self.tail = text[i:]

    def _put(self, ch):
        if 0 <= self.y < self.rows and 0 <= self.x < self.cols:
            self.chars[self.y][self.x] = ch
            self.rev[self.y][self.x] = self.reverse
        self.x += 1

    def _params(self, ps, default="0"):
        raw = ps.split(";")
        return [default if p == "" else p for p in raw]

    def _csi(self, ps, cmd):
        if cmd == "m":  # SGR: track reverse video only
            for p in self._params(ps, "0"):
                try:
                    v = int(p)
                except ValueError:
                    continue
                if v == 7:
                    self.reverse = True
                elif v == 27 or v == 0:
                    self.reverse = False
            return
        if cmd == "H":  # CUP
            p = self._params(ps, "1")
            try:
                row = int(p[0]) if len(p) > 0 else 1
                col = int(p[1]) if len(p) > 1 else 1
            except ValueError:
                row = col = 1
            self.y = max(0, row - 1)
            self.x = max(0, col - 1)
            return
        if cmd in "ABCD":
            try:
                n = max(1, int(ps) if ps else 1)
            except ValueError:
                n = 1
            if cmd == "A":
                self.y = max(0, self.y - n)
            elif cmd == "B":
                self.y = min(self.rows - 1, self.y + n)
            elif cmd == "C":
                self.x = min(self.cols - 1, self.x + n)
            elif cmd == "D":
                self.x = max(0, self.x - n)
            return
        if cmd == "K":  # erase in line
            p = self._params(ps, "0")[0]
            if p == "0":
                for x in range(self.x, self.cols):
                    self.chars[self.y][x] = " "
                    self.rev[self.y][x] = False
            elif p == "1":
                for x in range(0, self.x + 1):
                    self.chars[self.y][x] = " "
                    self.rev[self.y][x] = False
            else:
                for x in range(self.cols):
                    self.chars[self.y][x] = " "
                    self.rev[self.y][x] = False
            return
        if cmd == "J":  # erase in display
            p = self._params(ps, "0")[0]
            if p in ("0", ""):
                for y in range(self.y, self.rows):
                    for x in range(self.cols):
                        self.chars[y][x] = " "
                        self.rev[y][x] = False
            else:  # 2/3: whole screen
                for y in range(self.rows):
                    for x in range(self.cols):
                        self.chars[y][x] = " "
                        self.rev[y][x] = False
            return
        # everything else (cursor visibility, alt screen, modes): ignore

    # ------------------------------------------------------------- assertions

    def text_lines(self):
        return ["".join(row).rstrip() for row in self.chars]

    def has_text(self, needle: str) -> bool:
        return any(needle in line for line in self.text_lines())

    def has_reversed(self, needle: str) -> bool:
        """True if `needle` appears somewhere entirely in reverse video."""
        n = len(needle)
        for y in range(self.rows):
            row = self.chars[y]
            for x in range(0, self.cols - n + 1):
                if needle == "".join(row[x:x + n]) and all(
                    self.rev[y][x + k] for k in range(n)
                ):
                    return True
        return False

    def dump(self):
        out = ["    +" + "-" * self.cols + "+"]
        for row in self.text_lines():
            out.append("    |" + row.ljust(self.cols) + "|")
        out.append("    +" + "-" * self.cols + "+")
        return "\n".join(out)


# ------------------------------------------------------------------ pty driver

class Tui:
    def __init__(self, cwd, args=None):
        self.master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))
        self.proc = subprocess.Popen(
            [BIN] + list(args or []),
            stdin=slave,
            stdout=slave,
            stderr=slave,
            cwd=cwd,
            start_new_session=True,
            close_fds=True,
        )
        os.close(slave)
        fcntl.fcntl(self.master, fcntl.F_SETFL, os.O_NONBLOCK)
        self.grid = Grid(COLS, ROWS)

    def drain(self, seconds=0.45):
        """Collect output for a while, feeding the grid."""
        deadline = time.time() + seconds
        pending = 0.12
        while time.time() < deadline:
            r, _, _ = select.select([self.master], [], [], 0.02)
            if r:
                try:
                    data = os.read(self.master, 65536)
                except (OSError, BlockingIOError):
                    data = b""
                if data:
                    self.grid.feed(data)
                    pending = 0.12
                    continue
            if pending <= 0:
                break
            pending -= 0.02

    def send(self, keys: str):
        os.write(self.master, keys.encode("utf-8"))
        self.drain()

    def wait_for(self, needle: str, seconds=5.0) -> bool:
        """Drain until `needle` shows up (or the deadline passes)."""
        deadline = time.time() + seconds
        while time.time() < deadline:
            self.drain(0.25)
            if self.grid.has_text(needle):
                return True
        return self.grid.has_text(needle)

    def close(self):
        try:
            os.kill(self.proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.proc.wait()
        os.close(self.master)


# ------------------------------------------------------------------ the script

FAILURES = []


def check(tui, cond, label, detail=""):
    if cond:
        print(f"  ok   {label}")
    else:
        print(f"  FAIL {label}" + (f" — {detail}" if detail else ""))
        FAILURES.append(label)


def absent(tui, needle, label):
    check(tui, not tui.grid.has_text(needle), label, f"unexpectedly found {needle!r}")


def main():
    if not os.path.exists(BIN):
        print(f"missing binary {BIN} — run: cargo build --release")
        return 1

def run_steps(tui, tmpdir):
        # ---- menu: search for the ConfigMap kind and open it
        print("[1] open ConfigMap from the kind menu")
        if not tui.wait_for("crdforge"):
            print(f"  (child poll={tui.proc.poll()}, grid follows)")
            print(tui.grid.dump())
            raise RuntimeError("menu did not render")
        check(tui, tui.grid.has_text("crdforge") or tui.grid.has_text("kind"),
              "kind menu renders")
        tui.send("/")
        tui.send("configmap")
        check(tui, tui.grid.has_text("ConfigMap"), "search matches ConfigMap")
        tui.send(ENTER)
        tui.wait_for("binaryData")
        check(tui, tui.grid.has_text("binaryData") and tui.grid.has_text("immutable"),
              "browser tree for ConfigMap renders")

        # ---- the data map editor
        print("[2] data editor: multi-line value via |")
        tui.send("/" + "data" + ENTER)     # jumps to binaryData…
        tui.send(ESC)                      # close the search box
        tui.send("n")                      # next match: data
        tui.send(ENTER)                    # open the map editor
        tui.wait_for("(empty)")
        check(tui, tui.grid.has_text("(empty)"), "map editor opens empty")
        tui.send("a")                      # add a key
        check(tui, tui.grid.has_text("enter new key"), "add-key stage")
        tui.send("env.production" + ENTER)
        check(tui, tui.grid.has_text("enter value"), "add-value stage")

        # `|` on the empty input switches to block mode
        tui.send("|")
        check(tui, tui.grid.has_text("Enter: new line"), "| enters block mode")
        absent(tui, "|", "the | marker itself is not inserted")

        # Enter adds lines; text renders on separate rows
        tui.send("ADMIN_PASS=ADMIN" + ENTER + "ADMIN_USERNAME")
        has_both = tui.grid.has_text("ADMIN_PASS=ADMIN") and tui.grid.has_text("ADMIN_USERNAME")
        check(tui, has_both, "both lines render")
        # the two lines render on different rows => Enter made a real newline
        separate_rows = any(
            "ADMIN_PASS=ADMIN" in l and "ADMIN_USERNAME" not in l
            for l in tui.grid.text_lines()
        ) and any(
            "ADMIN_USERNAME" in l and "ADMIN_PASS=ADMIN" not in l
            for l in tui.grid.text_lines()
        )
        check(tui, separate_rows, "second line is on its own row")

        # ↑/↓ move between lines without committing
        tui.send(UP + UP + DOWN)
        check(tui, tui.grid.has_text("ADMIN_PASS=ADMIN"),
              "cursor movement keeps the text")

        # Tab commits the whole block as one value
        tui.send(TAB)
        check(tui, tui.grid.has_text("env.production: ADMIN_PASS=ADMIN ⏎ ADMIN_USERNAME"),
              "item shows with ⏎ markers")

        # `e` reopens a multi-line value directly in block mode
        tui.send("e")
        check(tui, tui.grid.has_text("Enter: new line"),
              "editing a ⏎ value starts in block mode")
        check(tui, tui.grid.has_text("ADMIN_PASS=ADMIN"),
              "reopened value shows its lines")
        tui.send(ESC)                     # discard the edit
        check(tui, tui.grid.has_text("env.production: ADMIN_PASS=ADMIN ⏎ ADMIN_USERNAME"),
              "Esc discards, item intact")
        tui.send(ESC)                     # close the editor, committing
        tui.drain(0.6)
        check(tui, tui.grid.has_text("{1}"), "data row shows {1} preview")

        # ---- live render: the value is a block scalar
        print("[3] render pane shows a YAML block scalar")
        tui.send("v")                     # help → render
        tui.drain(0.6)
        check(tui, tui.grid.has_text("env.production: |-"),
              "render shows |- block marker")
        check(tui, tui.grid.has_text("ADMIN_USERNAME"),
              "render shows the block content")

        # ---- enum picker wraps around
        print("[4] enum picker wraps with ↑")
        tui.send("/" + "immutable" + ENTER)  # land on the row…
        tui.send(ESC)                        # close the search
        tui.send(ENTER)                      # …and open the picker
        tui.drain(0.6)
        check(tui, tui.grid.has_text("true") and tui.grid.has_text("false"),
              "boolean picker opens")
        check(tui, tui.grid.has_reversed("true"), "first item highlighted")
        tui.send(UP)                      # 0 → wraps to 1
        check(tui, tui.grid.has_reversed("false"), "↑ wraps to the last item")
        check(tui, not tui.grid.has_reversed("true"), "first item unhighlighted")
        tui.send(ENTER)                   # choose false
        tui.drain(0.4)
        lines = " ".join(tui.grid.text_lines())
        check(tui, "immutable" in lines and "false" in lines,
              "immutable row previews false")

        # ---- plain text field: block mode, reopen, clear
        print("[5] text modal: block value, then clear")
        tui.send("/" + "namespace" + ENTER)  # metadata.namespace (no pattern)
        tui.send(ESC)                       # close the search
        tui.send(ENTER)                     # open the text modal
        tui.drain(0.6)
        check(tui, tui.grid.has_text("Enter: save"), "text modal opens single-line")
        tui.send("|" + "ns line one" + ENTER + "ns line two")
        check(tui, tui.grid.has_text("Enter: new line"),
              "| enters block mode in the text modal")
        tui.send(TAB)
        tui.drain(0.4)
        check(tui, tui.grid.has_text("ns line one ⏎ ns line two"),
              "tree preview shows ⏎")
        # reopen: prefilled, block mode
        tui.send(ENTER)
        check(tui, tui.grid.has_text("Enter: new line"),
              "multi-line value reopens in block mode")
        # clear it: backspace everything, Tab commits empty → field removed.
        # (the tree preview behind the modal still shows the old value until
        # the commit, so only assert after the Tab.)
        tui.send(BACKSPACE * 40)
        tui.send(TAB)
        tui.drain(0.4)
        absent(tui, "ns line one", "empty block clears the field")

        # set the name for the output file default
        tui.send("/" + "name" + ENTER)
        tui.send(ESC)                      # close the search
        tui.send(ENTER)                    # open the text modal on metadata.name
        tui.send("conf" + ENTER)           # single-line save
        tui.drain(0.4)
        check(tui, tui.grid.has_text("conf"), "name saved as conf")

        # ---- generate: block scalar in the written file
        print("[6] generate writes the manifest")
        tui.send("g")
        tui.drain(0.6)
        check(tui, tui.grid.has_text("conf.yaml"), "default path is conf.yaml")
        # with comments ON the data section sits below the fold: toggle them
        # off so the block scalar is visible in the preview pane
        tui.send("c")
        tui.drain(0.4)
        check(tui, tui.grid.has_text("env.production: |-"),
              "generate preview shows the block scalar")
        tui.send(ENTER)                   # write it
        tui.drain(0.6)
        check(tui, tui.grid.has_text("Manifest written"), "done screen")

        tui.send("q")
        tui.drain(0.3)


def main():
    if not os.path.exists(BIN):
        print(f"missing binary {BIN} — run: cargo build --release")
        return 1

    tmpdir = tempfile.mkdtemp(prefix="crdforge-smoke-")
    tui = Tui(tmpdir)
    try:
        run_steps(tui, tmpdir)
    except Exception as e:  # noqa: BLE001 — dump the screen, then fail
        print(f"\nERROR: {e}")
        print("last screen:\n" + tui.grid.dump())
        return 1
    finally:
        tui.close()

    # ---- file contents
    print("[7] written file")
    path = os.path.join(tmpdir, "conf.yaml")
    ok = os.path.exists(path)
    if not ok:
        print(f"  FAIL conf.yaml was not written to {tmpdir}")
        FAILURES.append("file written")
        return 1
    body = open(path).read()
    check(None, "apiVersion: v1" in body, "apiVersion present")
    check(None, "kind: ConfigMap" in body, "kind present")
    check(None, "name: conf" in body, "metadata name written")
    check(None, "env.production: |-" in body, "block scalar |- marker")
    check(None, re.search(r"^ {4}ADMIN_PASS=ADMIN$", body, re.M) is not None,
          "first block line indented")
    check(None, re.search(r"^ {4}ADMIN_USERNAME$", body, re.M) is not None,
          "second block line indented")
    check(None, "immutable: false" in body, "enum choice written")
    check(None, "ns line one" not in body, "cleared field stayed out")

    # a block scalar keeps its newlines on parse: verify the two content
    # lines sit between the `|-` marker and the next key
    seg = body[body.index("env.production: |-"):]
    seg = seg[:seg.index("immutable:")] if "immutable:" in seg else seg
    check(None, "ADMIN_PASS=ADMIN" in seg and "ADMIN_USERNAME" in seg,
          "block content directly under the marker")

    if FAILURES:
        print(f"\nSMOKE FAILED ({len(FAILURES)}): {', '.join(FAILURES)}")
        print("last screen:\n" + tui.grid.dump())
        return 1
    print("\nSMOKE OK — multi-line editing, wrap-around, block-scalar emission all verified")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
