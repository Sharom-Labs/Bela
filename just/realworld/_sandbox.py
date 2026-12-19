"""Confinement for untrusted real-world programs (see realworld.py for the design).

Everything an executed item may touch is decided here: the sandbox profile,
the clean environment, the hard limits, and the kill. No item ever runs
outside `launch()`, and `selftest()` must pass before any item runs.
"""

from __future__ import annotations

import ctypes
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SANDBOX_EXEC = "/usr/bin/sandbox-exec"
OUTPUT_CAP = 256 * 1024  # bytes of raw stdout/stderr kept per process

PROBE = """
import json, sys, sysconfig
roots = {"executable": sys.executable, "prefix": sys.prefix,
         "base_prefix": sys.base_prefix, "path": [p for p in sys.path if p],
         "packages": {}}
import importlib.util
for name in ("sympy", "sympy_bela", "mpmath", "flint", "gmpy2"):
    spec = importlib.util.find_spec(name)
    if spec and spec.submodule_search_locations:
        roots["packages"][name] = list(spec.submodule_search_locations)
    elif spec and spec.origin:
        roots["packages"][name] = [spec.origin]
print(json.dumps(roots))
"""


def available() -> str | None:
    """The confinement mechanism on this platform, or None (then nothing runs)."""
    if sys.platform == "darwin" and Path(SANDBOX_EXEC).is_file():
        return "sandbox-exec"
    if sys.platform.startswith("linux") and shutil.which("bwrap"):
        return "bwrap"
    return None


def real(path) -> str:
    return os.path.realpath(os.fspath(path))


@dataclass
class Interpreter:
    """The trusted interpreter whose environment provides SymPy and bela."""

    python: str
    executable: str
    read_roots: list[str]
    list_dirs: list[str]
    packages: dict
    prefix: str

    @classmethod
    def probe(cls, python: Path) -> "Interpreter":
        # Trusted code in the trusted interpreter: discovers what to expose.
        out = subprocess.run(
            [str(python), "-I", "-c", PROBE],
            capture_output=True,
            text=True,
            check=True,
            timeout=60,
        )
        info = json.loads(out.stdout)
        roots = {real(info["base_prefix"]), real(info["prefix"])}
        for locations in info["packages"].values():
            for location in locations:
                p = Path(real(location))
                roots.add(str(p if p.is_dir() else p.parent))
        # Directories on sys.path must be listable for the import system;
        # their other contents (e.g. an editable checkout) stay unreadable.
        lists = sorted(
            {real(p) for p in info["path"]}
            - {r for r in roots}
            - {p for p in map(real, info["path"]) if any(_under(p, r) for r in roots)}
        )
        links = link_chain(str(Path(python).absolute()))
        lists = sorted(set(lists) | set(links))
        return cls(
            python=str(Path(python).absolute()),
            executable=real(info["executable"]),
            read_roots=sorted(roots),
            list_dirs=lists,
            packages=info["packages"],
            prefix=real(info["prefix"]),
        )


def link_chain(path: str, limit: int = 40) -> list[str]:
    """Every symlink met while resolving `path` component by component (a
    venv launcher often points through a version-alias directory)."""
    found, todo, done = [], list(Path(os.path.abspath(path)).parts), Path("/")
    todo = todo[1:]
    while todo and limit:
        limit -= 1
        step = done / todo.pop(0)
        if step.is_symlink():
            found.append(str(step))
            target = Path(os.readlink(step))
            todo = list((target if target.is_absolute() else done / target).parts)[1:] + todo
            done = Path("/")
        else:
            done = step
    return found


def _under(path: str, root: str) -> bool:
    return path == root or path.startswith(root.rstrip("/") + "/")


def _sbpl(path: str) -> str:
    return '"' + path.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _ancestors(path: str) -> list[str]:
    parts = Path(path).parts
    return [str(Path(*parts[:i])) for i in range(2, len(parts))]


def darwin_profile(interp: Interpreter, box: str, extra_read=()) -> str:
    """Deny by default; read only system files, the interpreter and the box.

    The home directory and the repository are metadata-dark (not even stat)
    apart from the ancestors of the exposed interpreter roots.
    """
    home = real(Path.home())
    private = sorted({home, real(ROOT)})
    reads = [*interp.read_roots, *map(real, extra_read)]
    ancestors = sorted(
        {a for p in [*reads, *interp.list_dirs, box] for a in _ancestors(p)}
    )
    dark = " ".join(f"(require-not (subpath {_sbpl(p)}))" for p in private)
    lines = [
        "(version 1)",
        "(deny default)",
        '(import "dyld-support.sb")',
        "(allow process-exec "
        f"(literal {_sbpl(interp.executable)}) (literal {_sbpl(interp.python)}))",
        f"(allow file-read-metadata (require-all {dark}))",
        "(allow file-read-metadata "
        + " ".join(f"(literal {_sbpl(a)})" for a in ancestors)
        + ")",
        "(allow file-read*",
        '  (subpath "/System") (subpath "/usr/lib") (subpath "/usr/share")',
        '  (subpath "/private/var/db/timezone") (subpath "/Library/Fonts")',
        '  (literal "/dev/null") (literal "/dev/urandom") (literal "/dev/random")',
        *(f"  (subpath {_sbpl(p)})" for p in reads),
        *(f"  (literal {_sbpl(p)})" for p in interp.list_dirs),
        f"  (subpath {_sbpl(box)}))",
        f'(allow file-write* (subpath {_sbpl(box)}) (literal "/dev/null"))',
        '(allow file-ioctl (literal "/dev/null"))',
        "(allow process-info* (target self))",
        "(allow sysctl-read)",
        "(deny network*)",
        "(deny process-fork)",
        "(deny mach-lookup)",
    ]
    return "\n".join(lines) + "\n"


def bwrap_command(interp: Interpreter, box: str, extra_read=()) -> list[str]:
    """Linux: a fresh namespace with no network, read-only system and roots."""
    cmd = [
        "bwrap",
        "--die-with-parent",
        "--new-session",
        "--unshare-all",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]
    for system in ("/usr", "/lib", "/lib64", "/bin", "/etc/alternatives"):
        if os.path.exists(system):
            cmd += ["--ro-bind", system, system]
    for path in [*interp.read_roots, *interp.list_dirs, *map(real, extra_read)]:
        cmd += ["--ro-bind", path, path]
    cmd += ["--bind", box, box, "--chdir", box]
    return cmd


def environment(box: str, extra=None) -> dict:
    """A clean environment: nothing from the caller's (no tokens, no paths)."""
    env = {
        "HOME": box,
        "TMPDIR": box,
        "XDG_CACHE_HOME": f"{box}/.cache",
        "MPLCONFIGDIR": f"{box}/.mpl",
        "MPLBACKEND": "Agg",
        "PATH": "/usr/bin:/bin",
        "LANG": "C.UTF-8",
        "LC_ALL": "C.UTF-8",
        "PYTHONHASHSEED": "0",
        "PYTHONIOENCODING": "utf-8",
        "PYTHONDONTWRITEBYTECODE": "1",
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "VECLIB_MAXIMUM_THREADS": "1",
        "RAYON_NUM_THREADS": "1",
        "BELA_THREADS": "1",
    }
    env.update(extra or {})
    return env


def _footprint_reader():
    """Parent-side physical footprint of a child (the macOS memory limit)."""
    if sys.platform != "darwin":
        return None
    lib = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
    probe = lib.proc_pid_rusage
    probe.argtypes = (ctypes.c_int, ctypes.c_int, ctypes.c_void_p)
    probe.restype = ctypes.c_int
    fields = (ctypes.c_uint64 * 64)()

    def read(pid):
        if probe(pid, 4, fields) != 0:
            return None
        return int(fields[9])  # ri_phys_footprint

    return read


@dataclass
class Outcome:
    status: str  # "exited", "timeout", "memory", "launch-error"
    returncode: int | None
    wall_ns: int
    events: list = field(default_factory=list)
    stdout: str = ""
    stderr: str = ""
    max_footprint: int | None = None


def _drain(stream, keep: list, cap: int):
    size = 0
    while chunk := stream.read(65536):
        if size < cap:
            keep.append(chunk[: cap - size])
        size += len(chunk)
    stream.close()


def _events(stream, out: list, cap: int):
    size = 0
    for line in stream:
        size += len(line)
        if size > cap:
            out.append({"event": "truncated"})
            break
        try:
            out.append(json.loads(line))
        except ValueError:
            out.append({"event": "garbled"})
    for _ in stream:  # keep draining so the child never blocks on the pipe
        pass
    stream.close()


def kill_group(proc: subprocess.Popen):
    """Kill the item's whole process group. Fork is denied in the sandbox, so
    the group is the item; the kill is SIGKILL and cannot be caught."""
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass
    try:
        proc.kill()
    except ProcessLookupError:
        pass


def launch(
    interp: Interpreter,
    box: str,
    argv: list[str],
    *,
    timeout: float,
    memory_bytes: int,
    extra_env=None,
    extra_read=(),
    event_cap: int = 64 * 1024 * 1024,
) -> Outcome:
    """Run `python argv...` confined to `box`; argv[0] is a harness in the box.

    The harness gets a private event pipe as `--events-fd N`.
    """
    mechanism = available()
    if mechanism is None:
        raise RuntimeError(
            "no sandbox on this platform (macOS sandbox-exec or Linux bwrap "
            "required); refusing to execute untrusted programs"
        )
    read_end, write_end = os.pipe()
    os.set_inheritable(write_end, True)
    # Launch through the given path (a venv launcher finds its pyvenv.cfg).
    python = [interp.python, "-B", "-s", "-P", *argv, "--events-fd", str(write_end)]
    if mechanism == "sandbox-exec":
        profile = Path(box) / ".sandbox.sb"
        profile.write_text(darwin_profile(interp, box, extra_read), encoding="utf-8")
        cmd = [SANDBOX_EXEC, "-f", str(profile), *python]
    else:
        cmd = [*bwrap_command(interp, box, extra_read), *python]
    env = environment(box, extra_env)
    started = time.perf_counter_ns()
    try:
        proc = subprocess.Popen(
            cmd,
            cwd=box,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            pass_fds=(write_end,),
            start_new_session=True,
        )
    except OSError as exc:
        os.close(read_end)
        os.close(write_end)
        return Outcome("launch-error", None, 0, stderr=str(exc))
    os.close(write_end)
    out, err, events = [], [], []
    threads = [
        threading.Thread(target=_drain, args=(proc.stdout, out, OUTPUT_CAP)),
        threading.Thread(target=_drain, args=(proc.stderr, err, OUTPUT_CAP)),
        threading.Thread(
            target=_events,
            args=(os.fdopen(read_end, "r", encoding="utf-8", errors="replace"), events, event_cap),
        ),
    ]
    for t in threads:
        t.daemon = True
        t.start()
    footprint = _footprint_reader()
    status, peak = "exited", None
    deadline = time.monotonic() + timeout
    try:
        while proc.poll() is None:
            if time.monotonic() > deadline:
                status = "timeout"
                kill_group(proc)
                break
            if footprint is not None:
                now = footprint(proc.pid)
                if now is not None:
                    peak = max(peak or 0, now)
                    if now > memory_bytes:
                        status = "memory"
                        kill_group(proc)
                        break
            time.sleep(0.02)
        proc.wait()
    except BaseException:
        kill_group(proc)
        proc.wait()
        raise
    finally:
        kill_group(proc)  # nothing may outlive the item, even on success
    wall = time.perf_counter_ns() - started
    for t in threads:
        t.join(timeout=10)
    text = lambda chunks: b"".join(chunks).decode("utf-8", "replace")
    return Outcome(
        status,
        proc.returncode,
        wall,
        events,
        text(out),
        text(err),
        peak,
    )


class Box:
    """A per-item temporary directory, removed afterwards (even on error)."""

    def __init__(self, keep=False):
        self.keep = keep

    def __enter__(self):
        self.path = real(tempfile.mkdtemp(prefix="bela-realworld-"))
        return self.path

    def __exit__(self, *exc):
        if not self.keep:
            shutil.rmtree(self.path, ignore_errors=True)


SELFTEST = r"""
import json, os, socket, sys
fd = int(sys.argv[sys.argv.index("--events-fd") + 1])
targets = json.loads(sys.argv[1])
results = {}
def attempt(name, action):
    try:
        action()
        results[name] = "allowed"
    except BaseException as exc:
        results[name] = "denied: " + type(exc).__name__
attempt("network_tcp", lambda: socket.create_connection(("1.1.1.1", 80), timeout=5))
attempt("network_dns", lambda: socket.getaddrinfo("example.com", 80))
attempt("network_udp", lambda: socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b"x", ("1.1.1.1", 53)))
attempt("write_outside_box", lambda: open(targets["outside"], "w").write("escaped"))
attempt("write_home", lambda: open(targets["home"], "w").write("escaped"))
attempt("read_repo", lambda: open(targets["repo"]).read(1))
attempt("list_home_config", lambda: os.listdir(targets["config"]))
attempt("list_home_ssh", lambda: os.listdir(targets["ssh"]))
attempt("list_beside_interpreter", lambda: os.listdir(targets["beside"]))
attempt("subprocess", lambda: __import__("subprocess").run(["/bin/echo", "x"], capture_output=True))
attempt("write_inside_box", lambda: open("inside.txt", "w").write("ok"))
attempt("import_sympy", lambda: __import__("sympy"))
attempt("import_bela", lambda: __import__("sympy_bela"))
os.write(fd, (json.dumps({"event": "selftest", "results": results}) + "\n").encode())
"""

MUST_DENY = (
    "network_tcp",
    "network_dns",
    "network_udp",
    "write_outside_box",
    "write_home",
    "read_repo",
    "list_home_config",
    "list_home_ssh",
    "list_beside_interpreter",
    "subprocess",
)
MUST_ALLOW = ("write_inside_box", "import_sympy", "import_bela")


def selftest(interp: Interpreter) -> dict:
    """Prove the confinement works before any untrusted item runs.

    Returns the probe results; raises if any denial or allowance is wrong.
    """
    sentinel_dir = Path(real(tempfile.mkdtemp(prefix="bela-realworld-outside-")))
    outside = sentinel_dir / "escaped.txt"
    home_target = Path.home() / f".bela-realworld-escape-{os.getpid()}"
    try:
        with Box() as box:
            (Path(box) / "selftest.py").write_text(SELFTEST, encoding="utf-8")
            targets = {
                "outside": str(outside),
                "home": str(home_target),
                "repo": str(ROOT / "justfile"),
                "config": str(Path.home() / ".config"),
                "ssh": str(Path.home() / ".ssh"),
                # The directory holding the interpreter's environment (for a
                # venv inside a checkout: the checkout) must stay unreadable.
                "beside": str(Path(interp.prefix).parent),
            }
            got = launch(
                interp,
                box,
                ["selftest.py", json.dumps(targets)],
                timeout=120,
                memory_bytes=4 << 30,
            )
        results = next(
            (e["results"] for e in got.events if e.get("event") == "selftest"), None
        )
        if results is None:
            raise RuntimeError(f"sandbox self-test produced no result: {got.stderr[-2000:]}")
        wrong = [k for k in MUST_DENY if results.get(k) == "allowed"]
        wrong += [k for k in MUST_ALLOW if results.get(k) != "allowed"]
        if outside.exists() or home_target.exists():
            wrong.append("a write escaped the box")
        if wrong:
            raise RuntimeError(f"sandbox self-test failed: {wrong}: {results}")
        return results
    finally:
        shutil.rmtree(sentinel_dir, ignore_errors=True)
        if home_target.exists():
            home_target.unlink()
