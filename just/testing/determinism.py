# /// script
# requires-python = ">=3.12"
# ///
"""Replay a bounded set of determinism probes in fresh bela processes."""

import argparse
import json
import os
import subprocess
import sys
import time
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "just"))

import slots

SUITE = (
    "core/sorting",
    "core/symbol",
    "core/cache",
    "core/containers",
    "core/assumptions/test_symbol_custom_assumption_order.py",
    "logic/test_argset_unordered_ties.py",
    "logic/test_sat_order_native.py",
    "printing/str/test_str_printing.py",
    "series/limits/test_limit_oscillation.py",
    "solvers/solvers/test_solve_symbol_sets_and_rootof_equality.py",
)


def dump(path, value):
    # Only the observation labels are sorted; dicts *inside* observations
    # retain their order. LF and UTF-8 are fixed across platforms.
    rows = [json.dumps([key, value[key]], ensure_ascii=False) for key in sorted(value)]
    path.write_bytes(("\n".join(rows) + "\n").encode())


def read(path):
    rows = {}
    for row in path.read_bytes().splitlines():
        key, _ = json.loads(row)
        if key in rows:
            raise ValueError(f"duplicate observation {key!r} in {path}")
        rows[key] = row
    return rows


def compare(reference, candidate):
    a, b = read(reference), read(candidate)
    return [key for key in sorted(a.keys() | b.keys()) if a.get(key) != b.get(key)]


@contextmanager
def exact_slots(width, label, *, build=False):
    """Release partial grants before retrying; never launch an underfunded job."""
    deadline = time.monotonic() + 300
    while True:
        request = slots.build_allot if build else slots.allot
        with request(width, label) as held:
            grant = held[0] if build else held
            if grant >= width:
                yield grant
                return
        if time.monotonic() >= deadline or "BELA_SLOTS" in os.environ:
            raise SystemExit(f"{label}: needs {width} slots, got {grant}")
        time.sleep(2)


def run(args, width, label):
    out = args.output / label
    env = dict(os.environ, PYTHONHASHSEED="0", PYTHONUTF8="1", BELA_THREADS="1")
    for k in (
        "RAYON_NUM_THREADS",
        "OPENBLAS_NUM_THREADS",
        "OMP_NUM_THREADS",
        "MKL_NUM_THREADS",
        "NUMEXPR_NUM_THREADS",
        "VECLIB_MAXIMUM_THREADS",
    ):
        env[k] = "1"
    env.pop("PYTEST_ADDOPTS", None)
    env.pop("PYTEST_PLUGINS", None)
    command = [
        args.python,
        "-m",
        "just.testing._determinism_probes",
        str(out),
        *args.probe_args,
    ]
    with exact_slots(width, f"determinism {label}"):
        env.update(
            {
                k: os.environ[k]
                for k in ("BELA_SLOTS", "BELA_SLOTS_LOCAL")
                if k in os.environ
            }
        )
        with out.with_suffix(".log").open("wb") as log:
            subprocess.run(
                command,
                cwd=ROOT,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=300,
                check=True,
            )
    return out.with_suffix(".jsonl")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, default=ROOT / "target/determinism")
    p.add_argument("--python", default=sys.executable)
    p.add_argument("--seeds", nargs="+", type=int, default=[17, 83, 409])
    p.add_argument("--workers", nargs="+", type=int, choices=(2, 3), default=[2, 3])
    a = p.parse_args()
    if any(seed <= 0 for seed in a.seeds) or len(set(a.seeds)) != len(a.seeds):
        p.error("seeds must be unique positive integers")
    a.output = a.output.resolve()
    a.output.mkdir(parents=True, exist_ok=True)
    differences = {}

    def snapshot(label, width, *probe_args, against=None):
        a.probe_args = list(map(str, probe_args))
        target = run(a, width, label)
        if against is not None:
            differences[label] = compare(against, target)
            print(f"{label}: {len(differences[label])} different records", flush=True)
        return target

    suite = [f"tests/py/{path}" for path in SUITE]
    tests = snapshot("tests-reference", 1, "pytest", 0, *suite)
    construct = snapshot("construction-reference", 1, "construction", 0)
    values = {key: json.loads(row)[1] for key, row in read(construct).items()}
    differences["reference-cache-states"] = [
        f"{key} vs {other}"
        for key in sorted(values)
        if key.endswith(("-cold", "/cold"))
        for other in (key[:-4] + "warm", key[:-4] + "cleared")
        if other in values and values[key] != values[other]
    ]
    parallel = snapshot("parallel-reference", 1, "parallel", 0, 1)
    snapshot("tests-repeat", 1, "pytest", 0, *suite, against=tests)
    snapshot("construction-repeat", 1, "construction", 0, against=construct)
    for seed in a.seeds:
        snapshot(f"tests-{seed}", 1, "pytest", seed, *suite, against=tests)
        snapshot(f"construction-{seed}", 1, "construction", seed, against=construct)
        for width in a.workers:
            snapshot(
                f"parallel-{width}-{seed}",
                width,
                "parallel",
                seed,
                width,
                against=parallel,
            )

    # These test binaries inject yields inside scheduler and expression
    # tasks. No release-engine test hook.
    with exact_slots(
        max(a.workers), "determinism: Rust scheduling test", build=True
    ) as grant:
        env = dict(
            os.environ,
            CARGO_BUILD_JOBS=str(grant),
            RUST_TEST_THREADS="1",
            BELA_THREADS="1",
            BELA_DETERMINISM_WIDTHS=",".join(map(str, a.workers)),
            BELA_DETERMINISM_SEEDS=",".join(map(str, a.seeds)),
        )
        with (a.output / "rust-schedule.log").open("wb") as log:
            subprocess.run(
                [
                    "cargo",
                    "test",
                    "--offline",
                    "-p",
                    "bela-par",
                    "-p",
                    "bela-core",
                    "--test",
                    "determinism_schedule",
                    "--test",
                    "determinism_expression_region",
                    "--",
                    "--nocapture",
                ],
                cwd=ROOT,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=600,
                check=True,
            )
    metadata = {
        "commit": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        "workers": a.workers,
        "seeds": a.seeds,
        "differences": differences,
    }
    (a.output / "summary.json").write_text(
        json.dumps(metadata, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Raw transcripts and summary: {a.output}")


if __name__ == "__main__":
    main()
