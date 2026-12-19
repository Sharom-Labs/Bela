# /// script
# requires-python = ">=3.12"
# ///
"""Behaviour snapshot for the core restructuring: byte-compare bela's
outputs before and after a refactoring that must not change behaviour
(`docs/design/core-architecture.md`, section 7).

    just core-snapshot --write base      # record target/core-snapshot/base.txt
    just core-snapshot --compare base    # rerun, diff against it (exit 1 on any change)

Two sources of values, both run on bela only (no SymPy):

- every ``srepr`` of the printing parity corpus
  (``tests/py/printing/print_parity_corpus.txt``), sympified;
- the docstring examples of the modules in ``MODULES`` (``sympy`` renamed to
  ``sympy_bela``), run in order per docstring as doctest runs them. Their
  results are recorded (``repr`` or the exception), so constructors, methods
  and errors of those modules are covered, not only values that round-trip
  through ``srepr``.

For each value that is a ``Basic``: ``str``, ``srepr``, ``latex``, ``pretty``
(Unicode and ASCII), ``mathml``, the argument ``srepr``s in order and
``hash``; for the docstring values also the outcome of ``doit()``,
``evalf()``, ``conjugate()``, ``expand()``, ``simplify()``, ``factor()``,
``is_number`` and ``xreplace`` of the first free symbol (each under an alarm;
on the whole corpus they would take an hour). Runs in a child process with a fixed
``PYTHONHASHSEED``, after ``just build-ext``. Lines that differ between two
runs of the same build (timing, random examples) are recorded as unstable by
``--write`` (it runs twice) and skipped by ``--compare``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import concurrent.futures
import difflib
import os
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "core-snapshot"
CORPUS = ROOT / "tests" / "py" / "printing" / "print_parity_corpus.txt"
MODULES = (
    "sympy.physics",
    "sympy.tensor",
    "sympy.geometry",
    "sympy.matrices.expressions",
    "sympy.integrals",
    "sympy.series.formal",
    "sympy.series.fourier",
    "sympy.vector",
    "sympy.liealgebras",
    "sympy.unify",
    "sympy.multipledispatch",
    "sympy.categories",
    "sympy.diffgeom",
    "sympy.algebras",
    "sympy.printing",
    "sympy.codegen",
)
# `sympy.vector.basisdependent`: its `factor` docstring value is
# `(x + 2)**20000000*(...)`, whose `expand()` runs in Rust for hours (the
# alarm cannot interrupt it).
SKIP = (
    "sympy.plotting",
    "sympy.interactive",
    "sympy.testing",
    "sympy.this",
    ".tests",
    "sympy.vector.basisdependent",
)

CHILD = r"""
import contextlib, doctest, importlib, io, os, pkgutil, signal, sys
os.environ["MPLBACKEND"] = "Agg"
import sympy, sympy_bela
from sympy_bela.sympy import Basic, sympify, srepr, latex, pretty, mathml, simplify, factor

MODE, ARG, SKIP = sys.argv[1], sys.argv[2], tuple(sys.argv[3].split(","))

class Timeout(BaseException):
    pass

def alarm(*_):
    raise Timeout

if hasattr(signal, "SIGALRM"):
    signal.signal(signal.SIGALRM, alarm)
else:  # Windows: a timer thread raises in this one (not inside native code)
    import ctypes, threading
    _tid, _timer = threading.get_ident(), [None]

    class _Signal:
        def alarm(self, seconds):
            if _timer[0] is not None:
                _timer[0].cancel()
            if seconds:
                _timer[0] = threading.Timer(seconds, lambda: ctypes.pythonapi.PyThreadState_SetAsyncExc(
                    ctypes.c_ulong(_tid), ctypes.py_object(Timeout)))
                _timer[0].daemon = True
                _timer[0].start()

    signal = _Signal()
out = sys.stdout
real_stdout = sys.stdout

def emit(key, field, value):
    value = value.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")
    real_stdout.write(f"{key}\t{field}\t{value}\n")

def guarded(f, seconds=4):
    signal.alarm(seconds)
    try:
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return "ok:" + str(f())
    except Timeout:
        return "timeout"
    except Exception as e:
        return f"err:{type(e).__name__}: {e}"
    finally:
        signal.alarm(0)

def xreplaced(v):
    # `v` with its first free symbol (by name) replaced by itself plus one.
    free = sorted(getattr(v, "free_symbols", ()), key=str)
    if not free:
        return v.xreplace({})
    return v.xreplace({free[0]: free[0] + 1})

def record(key, v, ops=True):
    emit(key, "repr", guarded(lambda: repr(v)))
    if not isinstance(v, Basic):
        return
    emit(key, "type", type(v).__name__)
    fields = (
        ("str", lambda: str(v)),
        ("srepr", lambda: srepr(v)),
        ("latex", lambda: latex(v)),
        ("pretty", lambda: pretty(v)),
        ("pretty_ascii", lambda: pretty(v, use_unicode=False)),
        ("mathml", lambda: mathml(v)),
        ("args", lambda: [srepr(a) for a in v.args]),
        ("hash", lambda: hash(v)),
    )
    if ops:
        fields += (
        ("doit", lambda: srepr(v.doit())),
        ("evalf", lambda: srepr(v.evalf())),
        ("conjugate", lambda: srepr(v.conjugate())),
        ("expand", lambda: srepr(v.expand())),
        ("simplify", lambda: srepr(simplify(v))),
        ("factor", lambda: srepr(factor(v))),
        ("is_number", lambda: v.is_number),
        ("xreplace", lambda: srepr(xreplaced(v))),
        )
    for name, f in fields:
        emit(key, name, guarded(f))

if MODE == "corpus":
    for i, line in enumerate(open(ARG, encoding="utf-8").read().splitlines()):
        if not line:
            continue
        try:
            v = sympify(line)
        except Exception:
            continue
        record(f"corpus:{i}", v, ops=False)
    sys.exit(0)

if MODE == "list":
    names = []
    for top in ARG.split(","):
        pkg = importlib.import_module(top)
        names.append(top)
        if hasattr(pkg, "__path__"):
            names += [m.name for m in pkgutil.walk_packages(pkg.__path__, top + ".")]
    for name in sorted(set(names)):
        if not any(s in name for s in SKIP):
            print(name)
    sys.exit(0)

parser = doctest.DocTestParser()
finder = doctest.DocTestFinder(exclude_empty=True)
for name in ARG.split(","):
    try:
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            tests = finder.find(importlib.import_module(name))
    except BaseException:
        continue
    for t in sorted(tests, key=lambda t: t.name):
        ns = {}
        for j, ex in enumerate(parser.get_examples(t.docstring or "")):
            src = ex.source.replace("sympy", "sympy_bela.sympy")
            key = f"doc:{t.name}:{j}"
            signal.alarm(4)
            try:
                with contextlib.redirect_stdout(io.StringIO()) as buf, contextlib.redirect_stderr(io.StringIO()):
                    try:
                        code = compile(src, "<doctest>", "eval")
                    except SyntaxError:
                        exec(compile(src, "<doctest>", "exec"), ns)
                        v, ok = None, False
                    else:
                        v, ok = eval(code, ns), True
                signal.alarm(0)
                printed = buf.getvalue()
                if printed:
                    emit(key, "stdout", printed)
                if ok:
                    record(key, v)
            except Timeout:
                emit(key, "error", "timeout")
            except BaseException as e:
                signal.alarm(0)
                emit(key, "error", f"{type(e).__name__}: {e}")
"""


def child(mode: str, arg: str) -> tuple[int, list[str]]:
    env = dict(os.environ, PYTHONHASHSEED="0", MPLBACKEND="Agg", PYTHONUNBUFFERED="1")
    env.pop("VIRTUAL_ENV", None)
    cmd = [
        sys.executable,
        str(ROOT / "just" / "slots.py"),
        "-n",
        "1",
        "--",
        "uv",
        "run",
        "--no-sync",
        "python",
        "-c",
        CHILD,
        mode,
        arg,
        ",".join(SKIP),
    ]
    p = subprocess.run(
        cmd,
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=False,
        encoding="utf-8",
    )
    return p.returncode, [
        ln for ln in p.stdout.splitlines() if ln.count("\t") >= 2 or mode == "list"
    ]


def run() -> list[str]:
    """Every snapshot line. Modules run in batches, one process each; a batch
    whose process crashes is rerun one module per process, and a crashing
    module keeps the lines it printed (unbuffered) plus a `crash` line."""
    rc, out = child("corpus", str(CORPUS))
    if rc:
        raise SystemExit(f"snapshot corpus child failed ({rc})")
    rc, names = child("list", ",".join(MODULES))
    if rc:
        raise SystemExit(f"snapshot module listing failed ({rc})")
    batches = [names[i : i + 20] for i in range(0, len(names), 20)]

    def one(batch: list[str]) -> list[str]:
        rc, lines = child("modules", ",".join(batch))
        if rc == 0:
            return lines
        got = []
        for name in batch:
            rc, lines = child("modules", name)
            got += lines
            if rc:
                got.append(f"module:{name}\tcrash\t{rc}")
        return got

    # Batches are independent processes; each child holds one CPU slot, so
    # slots.py bounds the real concurrency. Results keep batch order.
    jobs = int(os.environ.get("BELA_SNAPSHOT_JOBS") or 6)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        for lines in pool.map(one, batches):
            out += lines
    return out


ROOT_PATH = re.compile(r"/[^\s'\"]*?/(python/sympy_bela/)")


def normal(line: str) -> str:
    """The line with the worktree's absolute path (in tracebacks and import
    errors) replaced, so snapshots of two worktrees compare."""
    return ROOT_PATH.sub(r"<root>/\1", line)


def keyed(lines: list[str]) -> dict[str, str]:
    out = {}
    for ln in lines:
        key, field, value = ln.split("\t", 2)
        out[f"{key}\t{field}"] = normal(value)
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument(
        "--write", metavar="NAME", help="record target/core-snapshot/NAME.txt"
    )
    g.add_argument("--compare", metavar="NAME", help="rerun and diff against NAME")
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    if args.write:
        first, second = keyed(run()), keyed(run())
        unstable = sorted(
            k for k in first.keys() | second.keys() if first.get(k) != second.get(k)
        )
        stable = [f"{k}\t{first[k]}" for k in first if k not in unstable]
        (OUT / f"{args.write}.txt").write_text(
            "\n".join(stable) + "\n", encoding="utf-8"
        )
        (OUT / f"{args.write}.unstable").write_text(
            "\n".join(unstable) + "\n", encoding="utf-8"
        )
        print(f"core-snapshot: {len(stable)} lines, {len(unstable)} unstable skipped")
        return 0
    base = [
        normal(ln)
        for ln in (OUT / f"{args.compare}.txt").read_text(encoding="utf-8").splitlines()
    ]
    unstable = set(
        (OUT / f"{args.compare}.unstable").read_text(encoding="utf-8").splitlines()
    )
    now = keyed(run())
    base_keys = [ln.rsplit("\t", 1)[0] for ln in base]
    known = set(base_keys)
    want = [ln for ln, k in zip(base, base_keys) if k in now]
    cur = [f"{k}\t{now[k]}" for k in base_keys if k in now]
    missing = [ln for ln, k in zip(base, base_keys) if k not in now]
    extra = [k for k in now if k not in unstable and k not in known]
    diff = list(difflib.unified_diff(want, cur, "before", "after", lineterm="", n=0))
    for ln in diff[:200] + missing[:20] + extra[:20]:
        print(ln)
    changed = sum(1 for d in diff if d.startswith("+") and not d.startswith("+++"))
    print(
        f"core-snapshot: {len(base)} lines compared, {changed} changed, "
        f"{len(missing)} missing, {len(extra)} new"
    )
    return 1 if diff or missing or extra else 0


if __name__ == "__main__":
    raise SystemExit(main())
