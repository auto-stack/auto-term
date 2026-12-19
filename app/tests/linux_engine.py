"""Linux cdylib checks. Supply the freshly built AUTOTERM_ENGINE_DLL."""
import ctypes as c
import os
from pathlib import Path
import resource
import subprocess
import sys
import tempfile
import time
import unittest


class LinuxEngine(unittest.TestCase):
    def run_case(self, name, diagnostic=None):
        library = Path(os.environ["AUTOTERM_ENGINE_DLL"])
        self.assertTrue(library.is_absolute() and library.is_file())
        with tempfile.TemporaryDirectory() as root:
            base = Path(root)
            cwd = base / "中文 cwd"
            cwd.mkdir()
            env = dict(HOME=root, XDG_CONFIG_HOME=str(base / "config"),
                       PATH="/usr/bin:/bin", LC_ALL="C.UTF-8", TMPDIR=root)
            result = subprocess.run(
                [sys.executable, "-B", str(Path(__file__).resolve()), "--probe", name, str(library)],
                env=env, cwd=cwd, timeout=6, capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("verified", result.stdout)
            if diagnostic:
                self.assertIn(diagnostic, result.stderr)

    def test_default_and_explicit_override(self):
        self.run_case("default")

    def test_xdg_profile_and_exit(self):
        self.run_case("profile")

    def test_signal(self):
        self.run_case("signal")

    def test_openpty_failure(self):
        self.run_case("limit", "openpty")

    def test_scroll_prefetch_before_next_dirty_read(self):
        self.run_case("prefetch")

    def test_bad_profile_shell(self):
        self.run_case("missing", "/nonexistent/autoterm-shell")


def probe(name, path):
    dll = c.CDLL(path)
    if path not in Path("/proc/self/maps").read_text():
        raise RuntimeError("wrong mapped library")

    def function(symbol, result, *types):
        f = getattr(dll, "autoterm_engine_" + symbol)
        f.argtypes = types
        f.restype = result
        return f

    ptr, num, text = c.c_void_p, c.c_int, c.c_char_p
    spawn = function("spawn_ex", ptr, text, c.POINTER(text), num, text, num, num)
    free = function("free", None, ptr)
    feed = function("feed_ready", num, ptr)
    rows = function("take_dirty_rows", num, ptr, ptr, num)
    row = function("row_text", num, ptr, num, text, num)
    exited = function("is_exited", num, ptr)
    write = function("write_input", None, ptr, text, c.c_size_t)
    pid = function("shell_pid", num, ptr)
    cwd = Path.cwd()
    directory = cwd.parent / "起点 01"
    directory.mkdir()
    profile = Path(os.environ["XDG_CONFIG_HOME"]) / "autoos/autoterm/config.toml"
    if name in ("profile", "missing"):
        program = "/nonexistent/autoterm-shell" if name == "missing" else "/bin/bash"
        profile.parent.mkdir(parents=True)
        profile.write_text(
            'default_profile="test"\n[[profiles]]\nname="test"\n'
            f'commandline="{program} --norc --noprofile"\nstarting_directory="{directory}"\n'
        )
    if name == "limit":
        # Exhaust descriptors only in this disposable process, after loading.
        old = resource.getrlimit(resource.RLIMIT_NOFILE)
        resource.setrlimit(resource.RLIMIT_NOFILE, (3, old[1]))
        try:
            handle = spawn(None, None, 0, None, 90, 12)
        finally:
            resource.setrlimit(resource.RLIMIT_NOFILE, old)
        if handle:
            free(handle)
            raise RuntimeError("openpty unexpectedly succeeded")
        # A new attempt with descriptors available must still work.

    def run(program, args, workdir, expected, command, marker):
        fd_count = len(os.listdir("/proc/self/fd"))
        handle = spawn(program, (text * len(args))(*args), len(args), workdir, 90, 12)
        if not handle:
            if name == "missing":
                return
            raise RuntimeError("spawn refused")
        child = Path("/proc") / str(pid(handle))
        try:
            if name == "missing":
                raise RuntimeError("invalid profile silently replaced")
            if child.joinpath("cwd").resolve() != expected:
                raise RuntimeError("wrong initial cwd")
            if child.joinpath("exe").resolve() != Path("/bin/bash").resolve():
                raise RuntimeError("wrong shell")
            write(handle, command, len(command))
            end = time.monotonic() + 2
            while True:
                feed(handle)
                rows(handle, None, 0)
                buf = c.create_string_buffer(1024)
                grid = []
                for i in range(12):
                    if row(handle, i, buf, len(buf)) <= 0:
                        raise RuntimeError("bad row")
                    grid.append(buf.value.decode().rstrip())
                if exited(handle) and any(s.startswith(marker) for s in grid):
                    break
                if time.monotonic() > end:
                    raise RuntimeError(grid)
                time.sleep(0.005)
            if name == "prefetch":
                # The native UI samples adjacent rows *between* two scrolls,
                # without consuming a new dirty set during the round trip.
                scroll = function("scroll", None, ptr, num)
                before = grid[0]
                scroll(handle, 3)
                row(handle, 0, buf, len(buf))
                above = buf.value.decode().strip()
                scroll(handle, -3)
                row(handle, 0, buf, len(buf))
                after = buf.value.decode().strip()
                if not before.isdecimal() or above != str(int(before) - 3) or after != before:
                    raise RuntimeError((before, above, after))
            if name != "signal" and ("answer=42" not in grid or grid.count(marker) != 1):
                raise RuntimeError(grid)
        finally:
            free(handle)
        if child.exists() or len(os.listdir("/proc/self/fd")) != fd_count:
            raise RuntimeError("child or descriptors leaked")

    if name == "signal":
        run(None, [], None, cwd, b"kill -KILL $$\r", "[AutoTerm signal: ")
    else:
        command = b"printf '\\nanswer=%d\\n' $((19+23)); exit 37\r"
        if name == "prefetch":
            command = b"seq 1 90; " + command
        run(None, [], None, directory if name == "profile" else cwd, command, "[AutoTerm exit: 37]")
        if name in ("default", "profile"):
            run(b"/bin/bash", [b"--norc"], os.fsencode(cwd), cwd,
                b"printf '\\nanswer=%d\\n' $((2*21)); exit 0\r", "[AutoTerm exit: 0]")
    print("verified")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--probe"]:
        probe(*sys.argv[2:])
    else:
        unittest.main()
