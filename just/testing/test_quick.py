# /// script
# requires-python = ">=3.12"
# ///
"""Fast check while iterating: Python tests in parallel, with the SymPy-suite
guard limited to the SymPy modules a change can affect. For a module
target only its own tests run (tests/py/<module>/ mirrors the packages).

    uv run just/testing/test_quick.py                  # infer targets from git diff
    uv run just/testing/test_quick.py discrete core/tests/test_arit.py
    just test-quick docs  # run executable user-guide examples only

With no arguments the targets come from the files changed since the branch
left main (committed or not):
  - python/sympy_bela/<pkg>/...  -> SymPy's <pkg> tests (e.g. categories)
  - anything shared (crates/, python/sympy_bela/*.py, bench/, pyproject.toml, ...)
    -> the whole guard, since it can break any module
  - only tests/ or docs/    -> no guard
Run `just test-py` (the full guard) before merging shared changes.

A change to any Rust file (or tests/thread_locals.txt) also runs the
thread-local registry guard first: about a second, and the check most often
missed at hand-in (crates/bela-par/tests/thread_local_guard.rs).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os
import subprocess
import time

from just.gate import nightly_coverage
from just.runtime import _slots_log

ROOT = Path(__file__).resolve().parents[2]
NO_GUARD_PREFIXES = ("tests/", "docs/", "just/", "justfile", ".claude/")


def git(*args: str) -> list[str]:
    out = subprocess.run(
        ["git", *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
        encoding="utf-8",
    )
    return [line for line in out.stdout.splitlines() if line]


def changed_files() -> set[str]:
    base = git("merge-base", "HEAD", "main")
    files = set(git("diff", "--name-only", base[0])) if base else set()
    files |= set(git("diff", "--name-only", "HEAD"))
    files |= set(git("ls-files", "--others", "--exclude-standard"))
    return files


def shared_files(files: set[str]) -> list[str]:
    """The changed files that make the whole guard run (shared code)."""
    out = []
    for f in sorted(files):
        if f.startswith(NO_GUARD_PREFIXES) or f in {"README.md", "python/README.md"}:
            continue
        parts = f.split("/")
        # A package under python/sympy_bela mirrors SymPy's package of that name.
        if f.startswith("python/sympy_bela/") and len(parts) > 3 and parts[2] != "printing":
            continue
        out.append(f)  # shared code: core, Rust crates, the runner, ...
    return out


def infer_targets(files: set[str]) -> list[str] | None:
    """SymPy test targets for the changed files; None means the whole guard."""
    if shared_files(files):
        return None
    return sorted(
        {f.split("/")[2] for f in files if f.startswith("python/sympy_bela/")}
        - {"printing"}
    )


def guards_to_prestart(targets: list[str] | None) -> str:
    """Which guard runs this session's tests include, to start them beside
    pytest's collection (`just/testing/test_python.py --prestart-guards`)."""
    if targets is None:
        return "suite,doctests"  # all of tests/py, both guards
    if targets:
        return "suite"  # the targets' own tests and the SymPy-suite guard
    return "doctests"  # all of tests/py but the SymPy-suite guard


def log_run(mode: str, targets, files: set[str], seconds: float, code: int) -> None:
    """One line in the slot log (`just slots report`) per run: how long it
    took, what it ran and, for whole-guard runs, which changes forced it."""
    shared = shared_files(files)
    _slots_log.record(
        "step",
        f"test-quick {mode}",
        0.0,
        seconds,
        code=code,
        targets=targets,
        changed=len(files),
        shared=shared[:20],
        shared_count=len(shared),
    )


def selection(targets, root=None, files=()):
    """Shared quick/retry selection; None is the whole guard, [] excludes it."""
    root = root or ROOT
    docs = "tests/py/docs"
    only_docs = bool(targets) and all(target == "docs" for target in targets)
    if only_docs:
        return [docs], {}
    run_docs = any(
        f.startswith("docs/guide/") or f == "python/README.md" for f in files
    )
    run_docs = run_docs or "docs" in (targets or ())
    targets = None if targets is None else [t for t in targets if t != "docs"]
    args = [f"--prestart-guards={guards_to_prestart(targets)}"]
    env = {}
    if targets is None or targets:
        env[nightly_coverage.GUARD_ENV] = json.dumps(
            nightly_coverage.guard_triggers(files)
        )
    if targets:
        env["SYMPY_SUITE_ONLY"] = ",".join(targets)
        dirs = {
            f"tests/py/{t}"
            if (root / "tests/py" / t).is_dir()
            else f"tests/py/{t.split('/')[0]}"
            for t in targets
        }
        selected = sorted(d for d in dirs if (root / d).is_dir())
        args += selected
        # Layout moves can place changed suites in fuzz/parity/guards rather
        # than the selected package directory. Keep these scopes in both runners.
        args += sorted(
            f
            for f in files
            if f.startswith("tests/py/")
            and f.endswith(".py")
            and Path(f).name.startswith("test_")
            and (root / f).is_file()
            and not any(f.startswith(d + "/") for d in selected)
        )
        args += ["tests/py/guards/test_sympy_suite.py"]
    elif targets is not None:
        changed_tests = sorted(
            f
            for f in files
            if f.startswith("tests/py/")
            and f.endswith(".py")
            and Path(f).name.startswith("test_")
            and (root / f).is_file()
        )
        if changed_tests:
            # Test-only edits need neither a package scope nor prestarted guards.
            args = changed_tests
        else:
            args += ["--ignore", "tests/py/guards/test_sympy_suite.py"]
    if run_docs and targets is not None and docs not in args:
        args = [arg for arg in args if not arg.startswith(docs + "/")]
        args.append(docs)
    if targets is None:
        args = nightly_coverage.tooling_scope([*args, "tests/py"], files)
    return args, env


def needs_thread_local_guard(files) -> bool:
    """A Rust change can add, move or delete a `thread_local!` static."""
    return any(f.endswith(".rs") or f == "tests/thread_locals.txt" for f in files)


def thread_local_guard() -> int:
    cmd = [
        "uv",
        "run",
        "--no-sync",
        "just/slots.py",
        "-n",
        "1",
        "--",
        "cargo",
        "test",
        "-q",
        "-p",
        "bela-par",
        "--test",
        "thread_local_guard",
    ]
    return subprocess.run(cmd, cwd=ROOT, check=False).returncode


def main() -> None:
    started = time.monotonic()
    targets = sys.argv[1:]
    files = changed_files()
    if not targets:
        inferred = infer_targets(files)
        if inferred is None:
            print("test-quick: shared code changed; checking the whole guard")
        elif inferred:
            print(f"test-quick: guard for {', '.join(inferred)}")
        else:
            print("test-quick: no SymPy module affected; skipping the guard")
        targets = inferred
    if needs_thread_local_guard(files) and thread_local_guard():
        print("test-quick: tests/thread_locals.txt is out of date (see above)")
        sys.exit(1)
    # Several agents run this at once, so a few CPU slots each (the SymPy-suite
    # children share this run's slots).
    jobs = os.environ.get("BELA_TEST_JOBS", "4")
    # Build while holding CPU slots first, so pytest's own `uv run` sync never
    # starts an unbudgeted rebuild.
    build = subprocess.run(["just", "build-ext"], cwd=ROOT, check=False)
    if build.returncode:
        sys.exit(build.returncode)
    cmd = [
        "uv",
        "run",
        "just/testing/test_python.py",
        "-q",
        "-n",
        jobs,
        "--dist",
        "loadfile",
    ]
    selected, settings = selection(targets, files=files)
    cmd += selected
    env = dict(os.environ, **settings)
    code = subprocess.run(cmd, cwd=ROOT, env=env, check=False).returncode
    mode = "whole" if targets is None else "targets" if targets else "no-guard"
    log_run(mode, targets, files, time.monotonic() - started, code)
    sys.exit(code)


if __name__ == "__main__":
    main()
