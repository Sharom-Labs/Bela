# /// script
# requires-python = ">=3.12"
# ///
"""Measure upstream scheduling/startup without pytest's shared-fixture label.

--empty measures fresh file imports only; it is a diagnostic, not a test gate.
The default executes every guarded name, including slow tests.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import importlib.util
import json
import os
from time import perf_counter

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "bench"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--empty", action="store_true")
    parser.add_argument("--jobs", type=int)
    parser.add_argument(
        "--startup", choices=("auto", "forkserver", "subprocess"), default="auto"
    )
    parser.add_argument(
        "--output", type=Path, default=ROOT / "target/guard-profile.json"
    )
    args = parser.parse_args()
    if args.jobs is not None and args.jobs < 1:
        parser.error("--jobs must be positive")
    os.environ["SYMPY_SUITE_SLOW"] = "1"
    spec = importlib.util.spec_from_file_location(
        "guard_profile_suite", ROOT / "bench/sympy_suite.py"
    )
    suite = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(suite)
    selected = {}
    for guard in (
        (ROOT / "tests/py/sympy_suite_passing.txt").read_text(encoding="utf-8").split()
    ):
        file, name = guard.split("::", 1)
        selected.setdefault(file, []).append(name)
    fallbacks = json.loads(
        (ROOT / "tests/py/sympy_suite_full_files.json").read_text(encoding="utf-8")
    )
    if args.empty:
        selected = {file: [] for file in selected}
    else:
        selected.update({file: None for file in fallbacks if file in selected})
    started = perf_counter()
    results = suite.run_files(
        sorted(selected), selected=selected, jobs=args.jobs, startup=args.startup
    )
    wall = perf_counter() - started
    files = {
        file: {**metrics, "test_seconds": sum(suite.TIMES.get(file, {}).values())}
        for file, metrics in suite.FILE_METRICS.items()
    }
    failures = {
        file: {name: result for name, result in row.items() if result != "pass"}
        for file, row in results.items()
    }
    failures = {file: row for file, row in failures.items() if row}
    artifact = {
        "empty": args.empty,
        "wall_seconds": wall,
        "startup_backend": suite.STARTUP_BACKEND,
        "preload": suite.PRELOAD_INFO,
        "files": files,
        "times": suite.TIMES,
        "outcomes": results,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(artifact, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    print(
        f"{'Import-only diagnostic' if args.empty else 'Guard execution'}: {wall:.3f}s wall; {len(results)} files"
    )
    print(f"Startup: {suite.STARTUP_BACKEND}; preload: {suite.PRELOAD_INFO}")
    for key in (
        "test_seconds",
        "bela_import_seconds",
        "shim_seconds",
        "test_import_seconds",
        "child_seconds",
        "pool_wait_seconds",
    ):
        print(
            f"{sum(row.get(key, 0.0) for row in files.values()):8.3f}s aggregate {key}"
        )
    print("Last 10 files to finish (relative to batch start; overlapping work):")
    for file, row in sorted(files.items(), key=lambda r: r[1]["finished_seconds"])[
        -10:
    ]:
        acquired = (
            row["attempts"][0]["acquired_seconds"]
            if row["attempts"]
            else row["started_seconds"]
        )
        print(
            f"{acquired:7.2f}s -> {row['finished_seconds']:7.2f}s  {row['test_seconds']:6.2f}s tests  {row['pool_wait_seconds']:6.2f}s pool wait  {file}"
        )
    print(f"Artifact: {args.output}")
    if failures:
        print(json.dumps(failures, indent=2))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
