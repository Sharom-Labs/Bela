# /// script
# requires-python = ">=3.12"
# ///
"""Run a representative Python test subset on every supported CPython.

    uv run just/testing/test_python_matrix.py                    # 3.11, 3.12, 3.13, 3.14, 3.15
    uv run just/testing/test_python_matrix.py --python 3.14.0 --python 3.13
    uv run just/testing/test_python_matrix.py --guard core,printing -- tests/py/core

CPython 3.11 gets a full-ABI wheel; the other versions share one abi3 wheel
(CPython >= 3.12). Each interpreter gets a throwaway environment under
target/python-matrix/: the
locked dependencies (uv.lock) and the wheel, so the tests import bela as a
user would; a second, bare environment gets only the wheel and its declared
dependencies and runs a smoke check. SymPy reference answers are computed
live by the same interpreter. Environments are deleted after each version
unless --keep. Missing interpreters are installed with
`uv python install` when possible, else reported as unavailable.

The default selection is tests/py except the SymPy doctest guard and the
costly integrals and series comparisons, with the SymPy-suite guard limited
to --guard modules: about ten minutes per version on four free slots. --full
runs all of tests/py with the whole guards. Arguments after `--` replace the
selection. Dependencies that cannot be installed on an interpreter (no wheel
yet for a pre-release, and the source build fails) are skipped and listed;
tests needing them skip or fail. A pass/fail matrix is printed at the end; the exit status is
nonzero if any version failed or could not be set up.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import shutil
import subprocess
import time
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "python-matrix"
DEFAULT_VERSIONS = ("3.11", "3.12", "3.13", "3.14", "3.15")
# SymPy-suite guard modules: the core, its printers and the heavy users of
# hashing/ordering, caching, pickling, random and numerical code.
DEFAULT_GUARD = "core,printing,simplify,polys,matrices,ntheory,sets,logic,utilities"
# Integrals and series are the costliest comparison suites (about 40% of the
# CPU time with references computed live); --full runs them too.
DEFAULT_SELECTION = (
    "tests/py",
    "--ignore=tests/py/guards/test_sympy_doctests.py",
    "--ignore=tests/py/integrals",
    "--ignore=tests/py/series",
)
FULL_SELECTION = ("tests/py",)


def run(cmd, *, env=None, check=False, capture=False):
    print("$", " ".join(map(str, cmd)), flush=True)
    return subprocess.run(
        [str(c) for c in cmd],
        cwd=ROOT,
        env=env,
        check=check,
        text=True,
        capture_output=capture,
        encoding="utf-8",
    )


def base_env() -> dict:
    env = dict(os.environ)
    # The runner itself may live in uv's isolated script environment.
    env.pop("VIRTUAL_ENV", None)
    env.pop("UV_PYTHON", None)
    return env


def find_python(spec: str, install: bool) -> str | None:
    """The interpreter path uv resolves for spec, installing it if allowed."""
    # --system: not the project's own .venv, which would match its version.
    find = ["uv", "python", "find", "--system", spec]
    found = run(find, capture=True)
    if found.returncode and install:
        run(["uv", "python", "install", spec])
        found = run(find, capture=True)
    return found.stdout.strip() if found.returncode == 0 else None


# The version, with a "t" for a free-threaded build.
VERSION_PROBE = (
    "import platform, sys; print(platform.python_version()"
    " + ('' if getattr(sys, '_is_gil_enabled', lambda: True)() else 't'))"
)


def interpreter_version(python: str) -> str:
    out = run(
        [
            python,
            "-c",
            VERSION_PROBE,
        ],
        capture=True,
    )
    return out.stdout.strip() or "?"


def venv_python(venv: Path) -> Path:
    return venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def build_wheel(native_python: str | None = None) -> Path:
    dist = OUT / "dist" / ("cp311" if native_python else "abi3")
    shutil.rmtree(dist, ignore_errors=True)
    env = base_env()
    # Select the ABI here, independent of a surrounding editable build.
    env.pop("MATURIN_PEP517_ARGS", None)
    flags = (
        [
            "--config-setting=maturin.build-args=--no-default-features --features=mimalloc"
        ]
        if native_python
        else []
    )
    run(
        [
            sys.executable,
            ROOT / "just" / "slots.py",
            "--build",
            "--",
            "uv",
            "build",
            "--wheel",
            "--python",
            native_python or sys.executable,
            "--out-dir",
            dist,
            *flags,
        ],
        env=env,
        check=True,
    )
    wheels = sorted(dist.glob("sympy_bela-*.whl"))
    tag = "cp311-cp311" if native_python else "cp312-abi3"
    if len(wheels) != 1 or f"-{tag}-" not in wheels[0].name:
        sys.exit(f"expected one {tag} wheel in {dist}, found {wheels}")
    return wheels[0]


# What a user does right after `pip install sympy-bela`, with nothing else installed.
BARE_SMOKE = (
    "import sympy_bela.sympy as s; x = s.Symbol('x');"
    "assert str(s.integrate(s.sin(x)**2, x)) == 'x/2 - sin(x)*cos(x)/2';"
    "assert s.factor(x**2 - 1) == (x - 1)*(x + 1);"
    "assert str(s.N(s.pi, 30)) == '3.14159265358979323846264338328'"
)


def bare_import(python: str, wheel: Path, env: dict) -> str:
    """Install only the wheel (and its declared dependencies) and use it."""
    bare = OUT / "bare"
    shutil.rmtree(bare, ignore_errors=True)
    try:
        ok = run(["uv", "venv", "-q", "--python", python, bare], env=env)
        if ok.returncode == 0:
            ok = run(
                ["uv", "pip", "install", "-q", "--python", venv_python(bare), wheel]
            )
        if ok.returncode:
            return "install failed"
        smoke = run([venv_python(bare), "-c", BARE_SMOKE], env=env)
        return "ok" if smoke.returncode == 0 else "FAIL"
    finally:
        shutil.rmtree(bare, ignore_errors=True)


def counts(junit: Path) -> dict:
    """Totals and failing node IDs from a pytest JUnit XML report."""
    result = {"passed": 0, "failed": 0, "errors": 0, "skipped": 0, "failures": []}
    if not junit.exists():
        return result
    for case in ET.parse(junit).getroot().iter("testcase"):
        outcome = "passed"
        for child in case:
            if child.tag == "failure":
                outcome = "failed"
            elif child.tag == "error":
                outcome = "errors"
            elif child.tag == "skipped" and outcome == "passed":
                outcome = "skipped"
        result[outcome] += 1
        if outcome in ("failed", "errors"):
            name = f"{case.get('classname', '')}::{case.get('name', '')}"
            result["failures"].append(name)
    return result


def install_dependencies(python: str, venv: Path, env: dict) -> list[str] | None:
    """Install uv.lock's dependencies into venv: the names that could not be
    installed (a pre-release interpreter may lack wheels that then fail to
    build from source), or None when the environment could not be made."""
    sync = [sys.executable, ROOT / "just" / "slots.py", "--", "uv", "sync"]
    sync += ["--frozen", "--no-install-project", "--python", python]
    if run(sync, env=env).returncode == 0:
        return []
    # One package at a time, at the locked versions, skipping failures.
    requirements = run(
        ["uv", "export", "--frozen", "--no-hashes", "--no-emit-project", "-q"],
        env=env,
        capture=True,
    )
    shutil.rmtree(venv, ignore_errors=True)
    if (
        requirements.returncode
        or run(["uv", "venv", "-q", "--python", python, venv]).returncode
    ):
        return None
    missing = []
    for line in requirements.stdout.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        install = ["uv", "pip", "install", "-q", "--python", venv_python(venv)]
        if run([*install, "--no-deps", line], env=env).returncode:
            missing.append(line.split("==")[0].split(";")[0].strip())
    return missing


# Compiled dependencies (distribution, module), dependencies first: a wheel
# built for another pre-release can install yet fail to import.
COMPILED = (
    ("numpy", "numpy"),
    ("scipy", "scipy"),
    ("matplotlib", "matplotlib"),
    ("numexpr", "numexpr"),
    ("symengine", "symengine"),
    ("casadi", "casadi"),
    ("cython", "Cython"),
)


def drop_unimportable(venv: Path, env: dict, missing: list[str]) -> None:
    """Uninstall compiled dependencies that don't import, adding them to
    missing, so the tests needing them skip instead of failing."""
    python = venv_python(venv)
    for dist, module in COMPILED:
        if dist in missing:
            continue
        if run([python, "-c", f"import {module}"], env=env, capture=True).returncode:
            run(["uv", "pip", "uninstall", "-q", "--python", python, dist], env=env)
            missing.append(f"{dist} (import failed)")


def test_version(spec, wheels, args, selection) -> dict:
    row = {"version": spec, "python": None, "status": "unavailable"}
    python = find_python(spec, install=not args.no_install)
    if python is None:
        return row
    row["python"] = interpreter_version(python)
    native = row["python"].startswith("3.11.")
    if native not in wheels:
        wheels[native] = build_wheel(python if native else None)
    wheel = wheels[native]
    row["bare import"] = bare_import(python, wheel, base_env())
    label = "py" + row["python"]
    venv = OUT / label
    shutil.rmtree(venv, ignore_errors=True)
    env = base_env()
    env["UV_PROJECT_ENVIRONMENT"] = str(venv)
    started = time.perf_counter()
    try:
        missing = install_dependencies(python, venv, env)
        if missing is not None:
            drop_unimportable(venv, env, missing)
        row["missing deps"] = ",".join(missing) if missing is not None else "?"
        installed = (
            missing is not None
            and not run(
                [
                    "uv",
                    "pip",
                    "install",
                    "--python",
                    venv_python(venv),
                    "--no-deps",
                    "--reinstall",
                    wheel,
                ],
                env=env,
            ).returncode
        )
        if not installed:
            row["status"] = "install failed"
            return row
        junit = OUT / f"{label}.xml"
        junit.unlink(missing_ok=True)
        env.pop("SYMPY_SUITE_ONLY", None)
        if args.guard:
            env["SYMPY_SUITE_ONLY"] = args.guard
        tested = run(
            [
                sys.executable,
                ROOT / "just" / "testing/test_python.py",
                "-q",
                "-n",
                args.jobs,
                "--dist",
                "loadfile",
                # SymPy references from this interpreter, computed once each
                # (the shared cache's entries are keyed by sys.version anyway).
                "--reference-mode=live",
                f"--junitxml={junit}",
                *selection,
            ],
            env=env,
        )
        row.update(counts(junit))
        row["status"] = "pass" if tested.returncode == 0 else "FAIL"
        return row
    finally:
        row["minutes"] = round((time.perf_counter() - started) / 60, 1)
        if not args.keep:
            shutil.rmtree(venv, ignore_errors=True)


def report(rows) -> None:
    header = (
        "version",
        "python",
        "bare import",
        "status",
        "passed",
        "failed",
        "errors",
        "skipped",
    )
    header += ("minutes", "missing deps")
    table = [header] + [tuple(str(row.get(h, "")) for h in header) for row in rows]
    widths = [max(len(r[i]) for r in table) for i in range(len(header))]
    print("\nPython version matrix")
    for i, r in enumerate(table):
        print("  ".join(c.ljust(w) for c, w in zip(r, widths)).rstrip())
        if i == 0:
            print("  ".join("-" * w for w in widths))
    for row in rows:
        if row.get("failures"):
            print(f"\n{row['python']} failures:")
            for name in row["failures"][:50]:
                print(f"  {name}")
            if len(row["failures"]) > 50:
                print(f"  ... and {len(row['failures']) - 50} more")


def main(argv) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "--python",
        action="append",
        dest="versions",
        help=f"interpreter request for uv (repeatable; default: {', '.join(DEFAULT_VERSIONS)})",
    )
    parser.add_argument(
        "--guard",
        default=DEFAULT_GUARD,
        help=f"SymPy modules/files of the SymPy-suite guard to run (default: {DEFAULT_GUARD})",
    )
    parser.add_argument(
        "--no-guard",
        dest="guard",
        action="store_const",
        const="",
        help="skip the SymPy-suite guard",
    )
    parser.add_argument(
        "--full",
        action="store_true",
        help="all of tests/py, with the whole SymPy-suite and doctest guards",
    )
    parser.add_argument("-n", "--jobs", default="4", help="CPU slots per run")
    parser.add_argument(
        "--keep", action="store_true", help="keep the environments and the wheel"
    )
    parser.add_argument(
        "--no-install",
        action="store_true",
        help="do not `uv python install` missing interpreters",
    )
    parser.add_argument("selection", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    selection = args.selection[1:] if args.selection[:1] == ["--"] else args.selection
    if args.full:
        selection, args.guard = selection or list(FULL_SELECTION), None
    selection = selection or list(DEFAULT_SELECTION)
    if args.guard == "":
        selection = [*selection, "--ignore=tests/py/guards/test_sympy_suite.py"]
    OUT.mkdir(parents=True, exist_ok=True)
    wheels = {}
    rows = []
    for spec in args.versions or DEFAULT_VERSIONS:
        rows.append(test_version(spec, wheels, args, selection))
        report(rows)
    (OUT / "summary.json").write_text(
        json.dumps(rows, indent=1), encoding="utf-8", newline="\n"
    )
    if not args.keep:
        shutil.rmtree(OUT / "dist", ignore_errors=True)
    report(rows)
    ok = all(row["status"] == "pass" and row.get("bare import") == "ok" for row in rows)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
