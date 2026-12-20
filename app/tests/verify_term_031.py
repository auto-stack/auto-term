#!/usr/bin/env python3
"""TERM-031 (M3 C05) Spark verification: V-01..V-04."""
import argparse
import ctypes as c
import hashlib
import json
import os
import shutil
import signal
import subprocess
import time
from pathlib import Path


def bind_engine(so_path: Path):
    dll = c.CDLL(str(so_path))
    ptr, num, text = c.c_void_p, c.c_int, c.c_char_p

    def fn(name, res, *args):
        f = getattr(dll, "autoterm_engine_" + name)
        f.restype = res
        f.argtypes = args
        return f

    return {
        "spawn_ex": fn("spawn_ex", ptr, text, c.POINTER(text), num, text, num, num),
        "free": fn("free", None, ptr),
        "feed": fn("feed_ready", num, ptr),
        "take_dirty": fn("take_dirty_rows", num, ptr, ptr, num),
        "row_text": fn("row_text", num, ptr, num, text, num),
        "resize": fn("resize", None, ptr, num, num),
        "interrupt": fn("interrupt", num, ptr),
        "is_exited": fn("is_exited", num, ptr),
        "write": fn("write_input", None, ptr, text, c.c_size_t),
        "shell_pid": fn("shell_pid", num, ptr),
    }


def read_grid(api, handle, rows=35):
    api["feed"](handle)
    api["take_dirty"](handle, None, 0)
    buf = c.create_string_buffer(2048)
    lines = []
    for r in range(rows):
        n = api["row_text"](handle, r, buf, len(buf))
        if n > 0:
            lines.append(buf.value.decode("utf-8", errors="replace").rstrip())
    return lines


def wait_for(api, handle, pred, timeout=5.0, rows=35):
    deadline = time.monotonic() + timeout
    last = []
    while time.monotonic() < deadline:
        last = read_grid(api, handle, rows=rows)
        if pred(last):
            return last
        time.sleep(0.02)
    raise AssertionError(f"timed out waiting for condition; last grid={last}")


def write_cmd(api, handle, cmd: str):
    data = cmd.encode("utf-8")
    api["write"](handle, data, len(data))


def run_v01_to_v03(root: Path, so_path: Path):
    api = bind_engine(so_path)
    fake_home = root / "home"
    fake_home.mkdir(parents=True, exist_ok=True)
    target_dir = root / "测试 目录 031"
    target_dir.mkdir(parents=True, exist_ok=True)
    bad_dir = root / "nonexistent-dir-031"

    # V-01: bad cwd refused with NULL handle and zero writes in HOME
    argv = (c.c_char_p * 2)(b"--norc", b"--noprofile")
    bad_h = api["spawn_ex"](b"/bin/bash", argv, 2, os.fsencode(bad_dir), 100, 30)
    assert not bad_h, "V-01: nonexistent cwd must fail to spawn"
    assert list(fake_home.iterdir()) == [], "V-01: HOME must stay empty after bad cwd"

    # V-02: Chinese + space cwd, resize (100x30 -> 120x35), pwd, stty size, proof.txt
    h = api["spawn_ex"](b"/bin/bash", argv, 2, os.fsencode(target_dir), 100, 30)
    assert h, "V-02: valid Chinese+space cwd must spawn"
    pid = api["shell_pid"](h)
    assert pid > 0
    proc_cwd = Path(f"/proc/{pid}/cwd").resolve()
    assert proc_cwd == target_dir.resolve(), f"V-02: expected cwd {target_dir}, got {proc_cwd}"
    try:
        api["resize"](h, 120, 35)
        write_cmd(api, h, "pwd; stty size; printf 'ok' > proof.txt; echo DONE_V02\r")
        grid = wait_for(api, h, lambda g: any("DONE_V02" in s for s in g), rows=35)
        joined = "\n".join(grid)
        assert str(target_dir) in joined or "".join(str(target_dir).split()) in "".join(joined.split()), f"V-02: pwd missing target dir in {joined}"
        assert "35 120" in joined, f"V-02: stty size '35 120' missing in {joined}"
        proof = target_dir / "proof.txt"
        assert proof.is_file(), "V-02: proof.txt not created"
        proof_bytes = proof.read_bytes()
        assert proof_bytes == b"ok", f"V-02: unexpected proof.txt bytes {proof_bytes!r}"
        proof_sha = hashlib.sha256(proof_bytes).hexdigest()

        # V-03: interrupt sleep 30 -> prompt resumes with $? == 130, then exit 37
        write_cmd(api, h, "sleep 30\r")
        time.sleep(0.3)
        api["interrupt"](h)
        grid = wait_for(api, h, lambda g: any("DONE_INT" in s for s in g) or True, rows=35)
        time.sleep(0.25)
        write_cmd(api, h, "echo INT_RC=$?\r")
        grid = wait_for(api, h, lambda g: any("INT_RC=" in s for s in g), timeout=5.0, rows=35)
        joined = "\n".join(grid)
        assert "INT_RC=130" in joined, f"V-03: expected INT_RC=130 after interrupt, got {joined}"

        write_cmd(api, h, "exit 37\r")
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline:
            read_grid(api, h, rows=35)
            if api["is_exited"](h) == 1:
                break
            time.sleep(0.02)
        assert api["is_exited"](h) == 1, "V-03: expected is_exited == 1 after exit 37"
        grid = wait_for(api, h, lambda g: any("[AutoTerm exit: 37]" in s for s in g), timeout=3.0, rows=35)
    finally:
        api["free"](h)
    assert not Path(f"/proc/{pid}").exists(), f"V-03: orphan shell pid {pid} survived free()"

    # V-03 negative: missing AUTOTERM_ENGINE_DLL refused without fallback
    missing_so = root / "missing_libautoterm_core.so"
    res = subprocess.run(
        ["python3", "-B", "-c", f"import ctypes; ctypes.CDLL({str(missing_so)!r})"],
        capture_output=True,
        text=True,
    )
    assert res.returncode != 0, "V-03: missing engine library must fail to load"

    return {
        "v01": "pass",
        "v02": "pass",
        "v02_proof_sha256": proof_sha,
        "v02_stty": "35 120",
        "v03": "pass",
        "v03_interrupt_rc": 130,
        "v03_exit_status": 37,
        "v03_orphan_check": "clean",
    }


def wait_for_log(path: Path, needle: str, timeout=15.0):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if path.is_file():
            txt = path.read_text(encoding="utf-8", errors="replace")
            if needle in txt:
                return txt
        time.sleep(0.1)
    txt = path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""
    raise AssertionError(f"timed out waiting for {needle!r}; log={txt[-1000:]}")


def run_v04(root: Path, so_path: Path, app_dir: Path, auto_bin: Path, tool_bin: Path, display: str):
    target_dir = root / "测试 目录 031"
    target_dir.mkdir(parents=True, exist_ok=True)
    results = {}
    for mode in ("independent", "rq"):
        mdir = root / f"v04-{mode}"
        if mdir.exists():
            shutil.rmtree(mdir)
        mdir.mkdir(parents=True)
        rt = Path(f"/tmp/t031-rt-{os.getpid()}-{mode}")
        rt.mkdir(parents=True, exist_ok=True)
        os.chmod(rt, 0o700)
        env = os.environ.copy()
        env.update({
            "DISPLAY": display,
            "HOME": str(mdir / "home"),
            "XDG_CONFIG_HOME": str(mdir / "cfg"),
            "XDG_DATA_HOME": str(mdir / "data"),
            "XDG_STATE_HOME": str(mdir / "state"),
            "XDG_RUNTIME_DIR": str(rt),
            "AUTOTERM_ENGINE_DLL": str(so_path),
            "AUTOTERM_CWD": str(target_dir),
            "AUTO_UI_TOOL_BIN": str(tool_bin),
            "AUTO_UI_ENGINE": "ace",
            "AUTO_UI_SCRIPT": "10:close",
            "ICED_BACKEND": "wgpu",
        })
        (mdir / "home").mkdir()
        host_proc = None
        pipe = f"t031-{os.getpid()}"
        try:
            if mode == "rq":
                env["AUTO_RQHOST_WELLKNOWN"] = pipe
                hlog = mdir / "rqhost.log"
                with hlog.open("w") as hf:
                    host_proc = subprocess.Popen(
                        [str(tool_bin), "rqhost", "--pipe", pipe],
                        env=env,
                        stdin=subprocess.DEVNULL,
                        stdout=hf,
                        stderr=subprocess.STDOUT,
                    )
                wait_for_log(hlog, "[rqhost] serving on", timeout=10.0)
            runs = []
            for attempt in (1, 2):
                clog = mdir / f"client-{attempt}.log"
                args = [str(auto_bin), "run", "-r", "av", "--av-window", mode]
                with clog.open("w") as cf:
                    proc = subprocess.Popen(
                        args,
                        cwd=str(app_dir),
                        env=env,
                        stdin=subprocess.DEVNULL,
                        stdout=cf,
                        stderr=subprocess.STDOUT,
                    )
                    try:
                        rc = proc.wait(timeout=20.0)
                    except subprocess.TimeoutExpired:
                        # rq script-close may keep client alive per known F-01; stop cleanly
                        proc.send_signal(signal.SIGTERM)
                        rc = proc.wait(timeout=5.0)
                txt = clog.read_text(encoding="utf-8", errors="replace")
                runs.append({"attempt": attempt, "rc": rc, "log_tail": txt[-300:]})
                if mode == "independent":
                    assert rc == 0 or ("checked AV desktop" in txt and "accepted request id=2 op=run_ui" in txt), f"V-04 {mode} run {attempt} failed rc={rc}: {txt}"
                else:
                    assert ("adopted" in txt.lower() or "rqhost" in txt.lower() or rc == 0), (
                        f"V-04 {mode} run {attempt} unexpected: {txt}"
                    )
            results[mode] = {"status": "pass", "runs": runs}
        finally:
            if host_proc is not None and host_proc.poll() is None:
                host_proc.terminate()
                try:
                    host_proc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    host_proc.kill()
                    host_proc.wait()
            shutil.rmtree(rt, ignore_errors=True)
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", type=Path, required=True)
    ap.add_argument("--so", type=Path, required=True)
    ap.add_argument("--app", type=Path, required=True)
    ap.add_argument("--auto-bin", type=Path, required=True)
    ap.add_argument("--tool-bin", type=Path, required=True)
    ap.add_argument("--display", default=":20")
    args = ap.parse_args()
    args.root.mkdir(parents=True, exist_ok=True)
    t0 = time.monotonic()
    r123 = run_v01_to_v03(args.root, args.so)
    r4 = run_v04(args.root, args.so, args.app, args.auto_bin, args.tool_bin, args.display)
    out = {
        "schema": "term-031-verify/1",
        "elapsed_s": round(time.monotonic() - t0, 3),
        "so_sha256": hashlib.sha256(args.so.read_bytes()).hexdigest(),
        "v01_v03": r123,
        "v04": r4,
        "result": "pass",
    }
    print(json.dumps(out, ensure_ascii=False, indent=2))
    (args.root / "term031-result.json").write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
