# /// script
# requires-python = ">=3.12"
# ///
"""Checks an agent branch runs while iterating and before handing it in:
the ones targeted iteration misses, then the quick tests. Not the merge
gate (`just test`).

Two levels. Per batch, the default skips everything that needs the
unoptimized engine builds (Rust unit tests, the C client, the coverage
guard), which recompile the large engine crates twice more on top of the
Python extension, and the per-call budget check (about three minutes).
Before handing in, `--full` adds them.

    uv run just/checks/pre_merge.py                 # test-quick targets from git diff
    uv run just/checks/pre_merge.py sets core       # explicit test-quick targets
    uv run just/checks/pre_merge.py --full sets     # hand-in: also Rust, C, guard
    uv run just/checks/pre_merge.py --pytest tests/py/tooling  # exact tooling/test scope

1. the class-signature table is current (`just gen-signatures --check`),
2. (--full) the Rust unit tests of the C API (its function table must
   list every `Func`) and of the engine crates pass,
3. the changed Rust and Python files are formatted and lint-clean,
4. (--full) the per-call cost of the shared native API's small calls
   stays within `bench/native_call_budget.json` (`just bench-calls
   --check`: bela only, about three minutes),
5. `just test-quick` with the given (or inferred) targets,
6. (--full) the shared-operation C ABI smoke (the complete client if the
   ABI or operation registry changed) and the coverage guard
   (`just native-coverage --check`).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import os
import subprocess
import time

from just.runtime import _slots_log

ROOT = Path(__file__).resolve().parents[2]
UV = ["uv", "run", "--no-sync"]
DIFF_BASE: str | None = None
# The crates whose unit tests targeted iteration doesn't run.
RUST_LIBS = [
    *("-p", "bela-core"),
    *("-p", "bela-polys"),
    *("-p", "bela-mp"),
    *("-p", "bela-ntheory"),
    *("-p", "bela-combinatorics"),
]


def changed_paths() -> set[str]:
    """Check lane changes, not inherited upstream formatting in a pending main merge.

    A pending main refresh has not advanced HEAD yet. Compare with its incoming
    parent so conflict resolutions and local additions remain checked without
    treating the already-upstream files as new lane edits. Other merges retain
    the ordinary branch-wide scope.
    """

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

    incoming = git("rev-parse", "-q", "--verify", "MERGE_HEAD")
    main_refresh = bool(incoming) and git("merge-base", incoming[0], "main") == incoming
    base = (
        [DIFF_BASE]
        if DIFF_BASE is not None
        else incoming
        if main_refresh
        else git("merge-base", "HEAD", "main")
    )
    files = set(git("diff", "--name-only", base[0])) if base else set()
    if not main_refresh:
        files |= set(git("diff", "--name-only", "HEAD"))
    files |= set(git("ls-files", "--others", "--exclude-standard"))
    return files


def changed(suffix: str) -> list[str]:
    return sorted(
        f for f in changed_paths() if f.endswith(suffix) and (ROOT / f).exists()
    )


def steps(
    targets: list[str], full: bool = False, *, pytest_scope: bool = False
) -> list[tuple[str, list[str]]]:
    rust, python = changed(".rs"), changed(".py")
    out = [
        ("operation claims", [*UV, "just/native/claim_op.py", "--check"]),
        ("signature table", [*UV, "just/docs/gen_signatures.py", "--check"]),
        ("directory layout", [*UV, "just/checks/layout_check.py"]),
    ]
    if full:
        out.append(
            (
                "Rust unit tests",
                [*UV, "just/testing/test_rust.py", "--", *RUST_LIBS, "--lib"],
            )
        )
    if rust:
        # All changed files are explicit. Do not recursively check unrelated
        # lane modules merely because ops/mod.rs has an appended registration.
        out.append(
            (
                "rustfmt",
                [
                    "rustfmt",
                    "--check",
                    "--edition",
                    "2024",
                    "--config",
                    "skip_children=true",
                    *rust,
                ],
            )
        )
    if python:
        out.append(("ruff format", [*UV, "ruff", "format", "--check", *python]))
        out.append(("ruff check", [*UV, "ruff", "check", *python]))
    if pytest_scope:
        out.append(
            (
                "targeted tests",
                [
                    *UV,
                    "just/testing/test_python.py",
                    "--stable-main",
                    "-q",
                    "-n",
                    os.environ.get("BELA_TEST_JOBS", "0"),
                    "--dist",
                    "loadfile",
                    "--prestart-guards=none",
                    *targets,
                ],
            )
        )
    else:
        out.append(("test-quick", [*UV, "just/testing/test_quick.py", *targets]))
    if full:
        # About three minutes with today's table: hand-in only.
        out.append(
            (
                "per-call budget",
                [*UV, "python", "just/benchmarks/bench_native_calls.py", "--check"],
            )
        )
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--pytest", action="store_true", dest="pytest_scope")
    parser.add_argument(
        "--diff-base",
        help="explicit branch-point commit for file checks; default is unchanged",
    )
    parser.add_argument("targets", nargs="*")
    args = parser.parse_args()
    global DIFF_BASE
    if args.diff_base:
        result = subprocess.run(
            [
                "git",
                "rev-parse",
                "--verify",
                "--end-of-options",
                f"{args.diff_base}^{{commit}}",
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
            encoding="utf-8",
        )
        if result.returncode:
            parser.error("--diff-base must resolve to a commit")
        DIFF_BASE = result.stdout.strip()
    if args.pytest_scope and (
        not args.targets
        or any(not target.startswith("tests/py/") for target in args.targets)
    ):
        parser.error("--pytest requires explicit tests/py/ paths (or node IDs)")
    for name, command in steps(args.targets, args.full, pytest_scope=args.pytest_scope):
        print(f"pre-merge: {name}", flush=True)
        started = time.monotonic()
        code = subprocess.run(command, cwd=ROOT, check=False).returncode
        # Each step's wall time goes to the slot log (`just slots report`).
        _slots_log.record(
            "step", f"pre-merge {name}", 0.0, time.monotonic() - started, code=code
        )
        if code:
            sys.exit(f"pre-merge: {name} failed")
    print("pre-merge: all checks passed")


if __name__ == "__main__":
    main()
