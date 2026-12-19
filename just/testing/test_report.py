# /// script
# requires-python = ">=3.12"
# ///
"""The slowest guarded SymPy tests of the last `just test-py` run: their
time on bela and, for comparison, on SymPy itself.

The bela times come from target/suite_times.json, which the SymPy-suite
guard writes. SymPy times are read from target/sympy_times.json (keyed by
the SymPy version). This report is cached-only unless --fill-baseline or
--fill-baseline-for FILE::TEST is explicitly requested. Only passing real
SymPy test invocations contribute timings. Those cached SymPy times come
from a different harness and run (no cache clearing, other machine load),
so no ratio against them is printed: bela/SymPy ratios come only from
the matched measurements of `just slowdown-sweep`
(target/slowdown_sweep.json). Baselines missing here are first copied
from the repository's other checkouts (they time SymPy itself, not bela, so any
checkout's are valid for the same SymPy version), and kept here.

    uv run just/testing/test_report.py [--top 30] [--fill-baseline]
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import math
import os
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
OURS = ROOT / "target" / "suite_times.json"
CACHE = ROOT / "target" / "sympy_times.json"
# Matched timings of `just slowdown-sweep`, relative to ROOT.
SWEEP = "target/slowdown_sweep.json"

# Times named tests of one SymPy test file under real SymPy.
SYMPY_TIMER = """
import importlib.util, json, signal, sys, time
sys.path.insert(0, sys.argv[1])
from sympy_suite import run_test
import sympy.testing.pytest as framework
path, names = sys.argv[2], set(sys.argv[3:])
spec = importlib.util.spec_from_file_location("t", path)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
def alarm(*_):
    raise TimeoutError('reference timing timeout')
use_alarm = hasattr(signal, 'SIGALRM')
if use_alarm:
    signal.signal(signal.SIGALRM, alarm)
for n, fn in vars(m).items():
    if n not in names or not callable(fn):
        continue
    if use_alarm:
        signal.alarm(60)
    t = time.perf_counter()
    try:
        run_test(fn, framework)
    except BaseException as error:
        print('UNAVAILABLE ' + json.dumps([n, type(error).__name__, str(error)]), flush=True)
    else:
        print('TIMING ' + json.dumps([n, time.perf_counter() - t]), flush=True)
    finally:
        if use_alarm:
            signal.alarm(0)
"""


def other_checkouts(root: Path) -> list[Path]:
    """The repository's other checkouts, found from the repository files
    under `root` (no subprocess): the main checkout and each linked one."""
    dot = root / ".git"
    try:
        if dot.is_file():
            text = dot.read_text(encoding="utf-8")
            gitdir = Path(text.split("gitdir:", 1)[1].strip())
            common = gitdir / (gitdir / "commondir").read_text(encoding="utf-8").strip()
        elif dot.is_dir():
            common = dot
        else:
            return []
        common = common.resolve()
        found = [common.parent]
        for entry in (common / "worktrees").glob("*/gitdir"):
            found.append(Path(entry.read_text(encoding="utf-8").strip()).parent)
    except (OSError, IndexError):
        return []
    here = root.resolve()
    return [path for path in found if path.resolve() != here]


def seed_baselines(known: dict, version: str) -> int:
    """Copy valid SymPy timings for `version` that `known` lacks from the
    other checkouts' caches; existing entries are never replaced."""
    added = 0
    for checkout in other_checkouts(ROOT):
        try:
            theirs = json.loads(
                (checkout / "target" / "sympy_times.json").read_text(encoding="utf-8")
            ).get(version, {})
        except (OSError, ValueError, AttributeError):
            continue
        if not isinstance(theirs, dict):
            continue
        for key, value in theirs.items():
            if (
                key not in known
                and isinstance(value, (int, float))
                and math.isfinite(value)
                and value > 0
            ):
                known[key] = value
                added += 1
    return added


def sympy_info() -> tuple[str, Path]:
    out = subprocess.run(
        [
            str(PY),
            "-c",
            "import sympy, os; print(sympy.__version__); print(os.path.dirname(sympy.__file__))",
        ],
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    ).stdout.split()
    return out[0], Path(out[1])


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--top", type=int, default=30)
    ap.add_argument(
        "--fill-baseline",
        action="store_true",
        help="time all missing guarded SymPy references (one-off, potentially slow)",
    )
    ap.add_argument(
        "--fill-baseline-for",
        action="append",
        default=[],
        metavar="FILE::TEST",
        help="time a specific missing SymPy reference (repeatable; does not fill other tests)",
    )
    args = ap.parse_args()
    if not OURS.exists():
        print("no target/suite_times.json: run `just test-py` first")
        return
    ours = json.loads(OURS.read_text(encoding="utf-8"))
    guarded = set(
        (ROOT / "tests" / "py" / "sympy_suite_passing.txt")
        .read_text(encoding="utf-8")
        .split()
    )
    flat = [
        (t, f, n)
        for f, tests in ours.items()
        for n, t in tests.items()
        if f"{f}::{n}" in guarded
    ]
    top = sorted(flat, reverse=True)[: args.top]

    version, root = sympy_info()
    cache = json.loads(CACHE.read_text(encoding="utf-8")) if CACHE.exists() else {}
    known = cache.setdefault(version, {})
    if seed_baselines(known, version):
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        CACHE.write_text(json.dumps(cache), encoding="utf-8", newline="\n")
    by_file: dict[str, list[str]] = {}
    requested = set(args.fill_baseline_for)
    available = {f"{f}::{n}" for _, f, n in flat}
    if requested - available:
        ap.error("no guarded timing for: " + ", ".join(sorted(requested - available)))
    filling = args.fill_baseline or bool(requested)
    for _, f, n in flat if filling else []:
        if requested and f"{f}::{n}" not in requested:
            continue
        if f"{f}::{n}" not in known:
            by_file.setdefault(f, []).append(n)
    if filling:
        print(
            f"Timing {sum(map(len, by_file.values()))} missing references across {len(by_file)} files...",
            flush=True,
        )
    for f, names in by_file.items():
        try:
            r = subprocess.run(
                [
                    str(PY),
                    "-c",
                    SYMPY_TIMER,
                    str(ROOT / "bench"),
                    str(root / f),
                    *names,
                ],
                capture_output=True,
                text=True,
                check=False,
                cwd=(root / f).parent,
                env=dict(os.environ, PYTHONHASHSEED="0"),
                timeout=180,
                encoding="utf-8",
            )
            output = r.stdout
        except subprocess.TimeoutExpired as error:
            output = error.stdout or ""
            if isinstance(output, bytes):
                output = output.decode(errors="replace")
        for line in output.splitlines():
            if line.startswith("TIMING "):
                n, t = json.loads(line[7:])
                known[f"{f}::{n}"] = t
            elif line.startswith("UNAVAILABLE "):
                n, kind, message = json.loads(line[len("UNAVAILABLE ") :])
                print(f"No passing SymPy timing for {f}::{n}: {kind}: {message}")
        missing = [n for n in names if f"{f}::{n}" not in known]
        if missing:
            print(f"No baseline recorded for {f}: {', '.join(missing)}")
        if filling:
            CACHE.write_text(json.dumps(cache), encoding="utf-8", newline="\n")

    sweep, swept_at = matched_sweep()
    print(f"\nSlowest {len(top)} guarded SymPy tests (bela vs SymPy {version}):")
    print(
        f"{'sympy_bela':>8} {'sympy':>8} {'matched':>8}  test\n"
        "(sympy: an unmatched single-run reference time, for scale only; matched:\n"
        " warm bela/SymPy ratio from `just slowdown-sweep` when it measured the test)"
    )
    for t, f, n in top:
        s = known.get(f"{f}::{n}")
        reference = f"{s:7.2f}s" if s is not None else f"{'—':>8}"
        row = sweep.get(f"{f}::{n}")
        matched = (
            f"{warm_ratio(row):7.2f}x" if row and "error" not in row else f"{'—':>8}"
        )
        print(f"{t:7.2f}s {reference} {matched}  {f}::{n}")
    report_sweep(sweep, swept_at)
    if any(f"{f}::{n}" not in known for _, f, n in top):
        print(
            "Fill missing references: just test-report --fill-baseline (may take several minutes)\n"
            "Or fill one: just test-report --fill-baseline-for FILE::TEST"
        )


def matched_sweep() -> tuple[dict, float | None]:
    """The last `just slowdown-sweep` rows (both engines timed by one
    harness, caches cleared, min of repeats) and when they were written."""
    try:
        sweep = ROOT / SWEEP
        rows = json.loads(sweep.read_text(encoding="utf-8"))
        return rows, sweep.stat().st_mtime
    except (OSError, ValueError):
        return {}, None


def warm_ratio(row: dict) -> float:
    return row["sympy_bela"]["min"] / max(row["sympy"]["min"], 1e-7)


def report_sweep(rows: dict, swept_at: float | None) -> None:
    """Tests slower than SymPy per the last matched sweep. Ratios of this
    run's guard times to cached SymPy single-run times are not shown: the
    two sides differ in harness, cache clearing and machine load, so they
    are dominated by artefacts (see just/benchmarks/slowdown_sweep.py)."""
    if swept_at is None:
        print(
            "\nbela/SymPy ratios: run `just slowdown-sweep` (or `just slowdown-guard`)"
            " for matched cold/warm timings."
        )
        return
    from just.benchmarks import slowdown_sweep

    args = argparse.Namespace(
        tolerance=1.10, floor=20e-6, cold_floor=1e-3
    )  # slowdown_sweep's defaults
    allowed = slowdown_sweep.allowlist()
    slow = sorted(
        (
            (warm_ratio(row), key, kind)
            for key, row in rows.items()
            if (kind := slowdown_sweep.classify(row, args)) in ("per-call", "one-time")
        ),
        reverse=True,
    )
    age = (time.time() - swept_at) / 3600
    print(
        f"\nSlower than SymPy in the last matched sweep ({len(rows)} tests, "
        f"{age:.0f}h old; `just slowdown-sweep --report {SWEEP}`):"
    )
    for ratio, key, kind in slow[:30]:
        mark = " (allowed)" if key in allowed else ""
        print(f"{ratio:8.2f}x  {kind:9} {key}{mark}")
    if not slow:
        print("    none")


if __name__ == "__main__":
    main()
