#!/usr/bin/env python3
"""PLAN-064 B-A04 / AC-A04 acceptance suite for auto-term.

Covers:
  1. Real ACE merged desktop cold boot, layout/grid state, and live actions.
  2. Real ACE split topology PTY ASCII + Chinese I/O, resize, dual-terminal
     pane isolation, close-pane cleanup & last-tab/unknown-pane refusals.
  3. Negative AUTO_UI_ENGINE=vm refusal on the ACE entry.
"""

from __future__ import annotations

import http.client
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time
import unittest

APP_ROOT = Path(__file__).resolve().parent.parent
REPO_ROOT = APP_ROOT.parent
APP_ENTRY = APP_ROOT / "src" / "front" / "app.at"
DEFAULT_TOOL = Path(
    r"D:\autostack\plan-artifacts\plan-064\auto-os\build\debug\auto-ui-tool.exe"
)
DEFAULT_DLL = REPO_ROOT / "target" / "debug" / "autoterm_core.dll"


def resolve_tool_bin() -> Path:
    env_bin = os.environ.get("AUTO_UI_ACE_BIN") or os.environ.get("AUTO_UI_TOOL_BIN")
    if env_bin:
        p = Path(env_bin)
        if not p.is_file():
            raise FileNotFoundError(f"AUTO_UI_TOOL_BIN not found: {p}")
        return p
    if DEFAULT_TOOL.is_file():
        return DEFAULT_TOOL
    raise FileNotFoundError(f"auto-ui-tool.exe not found at {DEFAULT_TOOL}")


def resolve_engine_dll() -> Path:
    env_dll = os.environ.get("AUTOTERM_ENGINE_DLL")
    if env_dll:
        p = Path(env_dll)
        if not p.is_file():
            raise FileNotFoundError(f"AUTOTERM_ENGINE_DLL not found: {p}")
        return p
    if DEFAULT_DLL.is_file():
        return DEFAULT_DLL
    raise FileNotFoundError(f"autoterm_core.dll not found at {DEFAULT_DLL}")


def http_json(
    base_url: str, method: str, path: str, body: dict | None = None, timeout: float = 5.0
) -> tuple[int, object]:
    m = re.match(r"^http://([^:/]+):(\d+)(/.*)$", base_url.rstrip("/"))
    if not m:
        raise ValueError(f"invalid base_url: {base_url}")
    host, port, prefix = m.group(1), int(m.group(2)), m.group(3)
    conn = http.client.HTTPConnection(host, port, timeout=timeout)
    try:
        data = json.dumps(body).encode("utf-8") if body is not None else None
        headers = {"Content-Type": "application/json"} if data is not None else {}
        conn.request(method, prefix + path, data, headers)
        resp = conn.getresponse()
        raw = resp.read().decode("utf-8", errors="replace")
        return resp.status, json.loads(raw) if raw else None
    finally:
        conn.close()


def package_states(ev: dict, instance: int = 0) -> dict:
    sessions = ev.get("sessions") or []
    if not sessions:
        raise AssertionError("evidence missing sessions")
    st = sessions[0].get("package_states") or []
    if instance >= len(st):
        raise AssertionError(f"missing package_states[{instance}] (len={len(st)})")
    return dict(st[instance])


def package_actions(ev: dict, instance: int = 0) -> list[dict]:
    sessions = ev.get("sessions") or []
    if not sessions:
        raise AssertionError("evidence missing sessions")
    acts = sessions[0].get("package_actions") or []
    if instance >= len(acts):
        raise AssertionError(f"missing package_actions[{instance}] (len={len(acts)})")
    return list(acts[instance])


def wait_for_tick_text(
    base_url: str, needles: tuple[str, ...], timeout: float = 8.0
) -> str:
    deadline = time.monotonic() + timeout
    last_text = ""
    while time.monotonic() < deadline:
        st, lines = http_json(base_url, "POST", "/api/term/tick", {})
        if st == 200 and isinstance(lines, list):
            last_text = "\n".join(str(x) for x in lines)
            if all(n in last_text for n in needles):
                return last_text
        time.sleep(0.08)
    raise AssertionError(f"timed out waiting for {needles!r}; last_text={last_text!r}")


def poll_until_absent_or_present(
    base_url: str,
    required: tuple[str, ...],
    forbidden: tuple[str, ...],
    timeout: float = 8.0,
) -> str:
    text = wait_for_tick_text(base_url, required, timeout=timeout)
    for bad in forbidden:
        if bad in text:
            raise AssertionError(f"unexpected {bad!r} leaked into pane output: {text!r}")
    return text


class AutoTermAceAcceptanceTests(unittest.TestCase):
    def test_01_ace_merged_cold_boot_and_lifecycle(self) -> None:
        tool = resolve_tool_bin()
        dll = resolve_engine_dll()
        with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tf:
            evp = Path(tf.name)
        try:
            env = os.environ.copy()
            env.update(
                {
                    "AUTOTERM_ENGINE_DLL": str(dll),
                    "AUTO_UI_ENGINE": "ace",
                    "AUTO_UI_HOLD_MS": "6000",
                    "AUTO_UI_MIN_FRAMES": "2",
                    "AUTO_UI_EVIDENCE_PATH": str(evp),
                }
            )
            with tempfile.TemporaryFile(mode="w+b") as out_f, tempfile.TemporaryFile(
                mode="w+b"
            ) as err_f:
                proc = subprocess.run(
                    [str(tool), "--internal-vm-exec-ace", str(APP_ENTRY)],
                    cwd=str(APP_ROOT),
                    env=env,
                    stdin=subprocess.DEVNULL,
                    stdout=out_f,
                    stderr=err_f,
                    timeout=45,
                )
                out_f.seek(0)
                err_f.seek(0)
                stdout = out_f.read().decode("utf-8", errors="replace")
                stderr = err_f.read().decode("utf-8", errors="replace")
            self.assertEqual(proc.returncode, 0, f"stdout={stdout}\nstderr={stderr}")
            self.assertIn("topology: merged", stdout, stdout)
            self.assertTrue(evp.is_file() and evp.stat().st_size > 0)
            ev = json.loads(evp.read_text(encoding="utf-8"))
            st = package_states(ev)
            self.assertEqual(st.get("slot1"), 1, st)
            self.assertEqual(st.get("key1"), "pane-1", st)
            self.assertEqual(st.get("cols"), 100, st)
            self.assertEqual(st.get("rows"), 30, st)
            self.assertEqual(st.get("g1c"), 100, st)
            self.assertEqual(st.get("g1r"), 30, st)
            self.assertGreater(int(st.get("w1", 0)), 0, st)
            self.assertGreater(int(st.get("h1", 0)), 0, st)
            self.assertGreaterEqual(int(st.get("lastVer", 0)), 1, st)
            self.assertIs(st.get("dark_mode"), True, st)
            msgs = {str(row.get("message", "")) for row in package_actions(ev)}
            for expected_msg in (
                "TabActivate",
                "NewTab",
                "Split",
                "CloseFocusPane",
                "Zoom",
                "SchemeToggle",
                "Shortcut",
            ):
                self.assertIn(expected_msg, msgs, msgs)
        finally:
            evp.unlink(missing_ok=True)

    def test_02_ace_split_pty_io_chinese_resize_dual_isolation_and_close(self) -> None:
        tool = resolve_tool_bin()
        dll = resolve_engine_dll()
        with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tf:
            evp = Path(tf.name)
        env = os.environ.copy()
        env.update(
            {
                "AUTOTERM_ENGINE_DLL": str(dll),
                "AUTO_UI_BACK_TOPOLOGY": "split",
                "AUTO_UI_ENGINE": "ace",
                "AUTO_UI_HOLD_MS": "9000",
                "AUTO_UI_MIN_FRAMES": "2",
                "AUTO_UI_EVIDENCE_PATH": str(evp),
            }
        )
        proc = subprocess.Popen(
            [str(tool), "--internal-vm-exec-ace", str(APP_ENTRY)],
            cwd=str(APP_ROOT),
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )

        def _cleanup() -> None:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
            if proc.stdout:
                proc.stdout.close()
            evp.unlink(missing_ok=True)

        self.addCleanup(_cleanup)

        base_url = None
        assert proc.stdout is not None
        deadline = time.monotonic() + 15.0
        while time.monotonic() < deadline:
            line = proc.stdout.readline()
            if not line:
                break
            m = re.search(r"http://127\.0\.0\.1:\d+/apps/checked-desktop", line)
            if m:
                base_url = m.group(0)
                break
        self.assertIsNotNone(base_url, "failed to observe split back-proxy loopback URL")
        assert base_url is not None

        # Initial tick boots pane-1 PTY.
        st, _ = http_json(base_url, "POST", "/api/term/tick", {})
        self.assertEqual(st, 200)

        # PTY ASCII + Chinese I/O on pane-1.
        for cmd in (
            "chcp 65001",
            "echo ACE_PTY_P1_ALPHA",
            "echo 中文终端测试_A04",
        ):
            st, _ = http_json(base_url, "POST", "/api/term/send", {"line": cmd})
            self.assertEqual(st, 200)
        wait_for_tick_text(
            base_url, ("ACE_PTY_P1_ALPHA", "中 文 终 端 测 试 _A04"), timeout=8.0
        )

        # Resize pane-1 to 84x26.
        st, applied = http_json(
            base_url,
            "POST",
            "/api/mux/pane-resize-request",
            {"key": "pane-1", "geom": "84x26"},
        )
        self.assertEqual(st, 200)
        self.assertEqual(applied, 1)
        http_json(base_url, "POST", "/api/term/tick", {})
        http_json(base_url, "POST", "/api/term/apply-resize", {})
        st, cols = http_json(base_url, "GET", "/api/mux/cols")
        self.assertEqual((st, cols), (200, 84))
        st, rows = http_json(base_url, "GET", "/api/mux/rows")
        self.assertEqual((st, rows), (200, 26))

        # Split to create pane-2 and verify dual-terminal isolation.
        st, pane2_id = http_json(base_url, "POST", "/api/mux/split", {"axis": 1})
        self.assertEqual(st, 200)
        self.assertIsInstance(pane2_id, int)
        self.assertGreater(pane2_id, 1)

        st, foc = http_json(base_url, "POST", "/api/mux/focus", {"pane_id": pane2_id})
        self.assertEqual((st, foc), (200, 1))
        st, _ = http_json(
            base_url, "POST", "/api/term/send", {"line": "echo ACE_PTY_P2_BETA"}
        )
        self.assertEqual(st, 200)
        poll_until_absent_or_present(
            base_url,
            required=("ACE_PTY_P2_BETA",),
            forbidden=("ACE_PTY_P1_ALPHA",),
            timeout=8.0,
        )

        # Switch focus back to pane-1 and verify pane-1 output is isolated.
        st, foc1 = http_json(base_url, "POST", "/api/mux/focus", {"pane_id": 1})
        self.assertEqual((st, foc1), (200, 1))
        poll_until_absent_or_present(
            base_url,
            required=("ACE_PTY_P1_ALPHA",),
            forbidden=("ACE_PTY_P2_BETA",),
            timeout=8.0,
        )

        # Negative & lifecycle close-pane checks.
        st, unk = http_json(base_url, "POST", "/api/mux/close-pane", {"pane_id": 9999})
        self.assertEqual((st, unk), (200, -1))
        st, closed = http_json(
            base_url, "POST", "/api/mux/close-pane", {"pane_id": pane2_id}
        )
        self.assertEqual((st, closed), (200, 1))
        st, refused_last = http_json(
            base_url, "POST", "/api/mux/close-pane", {"pane_id": 1}
        )
        self.assertEqual((st, refused_last), (200, 0))

        # Wait for clean exit at AUTO_UI_HOLD_MS.
        rc = proc.wait(timeout=20)
        self.assertEqual(rc, 0)
        self.assertTrue(evp.is_file() and evp.stat().st_size > 0)

    def test_03_vm_engine_negative_refusal(self) -> None:
        tool = resolve_tool_bin()
        env = os.environ.copy()
        env.update(
            {
                "AUTO_UI_ENGINE": "vm",
                "AUTO_UI_HOLD_MS": "1000",
                "AUTO_UI_MIN_FRAMES": "1",
            }
        )
        with tempfile.TemporaryFile(mode="w+b") as out_f, tempfile.TemporaryFile(
            mode="w+b"
        ) as err_f:
            proc = subprocess.run(
                [str(tool), "--internal-vm-exec-ace", str(APP_ENTRY)],
                cwd=str(APP_ROOT),
                env=env,
                stdin=subprocess.DEVNULL,
                stdout=out_f,
                stderr=err_f,
                timeout=30,
            )
        self.assertNotEqual(proc.returncode, 0)


if __name__ == "__main__":
    unittest.main()
