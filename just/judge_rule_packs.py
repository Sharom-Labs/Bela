# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Judge a source-registered FullSimplify rule pack in the current worktree."""

from __future__ import annotations

import json
import os
import subprocess
import sys

import simp_audit as audit
from benchmarks import bench_native_calls as calls

POLICY = audit.HOLDOUT.with_name("rule-pack-baseline.json")
OUTPUT = audit.ROOT / "target/rule-pack-judge"


def holdout_failures(report, baseline):
    if report["holdout_sha256"] != baseline["holdout_sha256"]:
        return ["the frozen holdout digest changed"]
    failures = []
    rows = report["engines"]["Native"]["cases"]
    expected = baseline["holdout_native"]
    if len(rows) != len(expected) or {row["id"] for row in rows} != expected.keys():
        return ["the holdout case IDs changed"]
    if report["native_floor_violations"]:
        failures.append("held-out dialect-size regression")
    for row in rows:
        old = expected[row["id"]]
        status = row["status"]
        if status == "pass":
            if old.get("size_hit") and row["result_size"] > row["target_size"]:
                failures.append(f"{row['id']}: lost held-out size hit")
            if old.get("exact_hit") and not row["exact_target"]:
                failures.append(f"{row['id']}: lost held-out exact hit")
        else:
            failures.append(f"{row['id']}: {status} on held-out input")
    return failures


def budget_failures(measured, official, existing):
    failures = {}
    for name, budget in official.items():
        if name not in measured:
            failures[name] = f"missing native-call measurement: {name}"
            continue
        limit = max(budget, existing.get(name, 0))
        # The checked-in limits and benchmark report use one decimal place.
        if round(measured[name], 1) > limit:
            failures[name] = (
                f"{name}: {measured[name]:.1f} > {limit:.1f} calibrated call units"
            )
    return failures


def measure_budgets(limits, legacy_by_unit):
    unit, raw = calls.run("sympy_bela", 20000, 7)
    initial = calls.budget_units(raw)
    legacy = legacy_by_unit.get(unit, {})
    retries = {}
    # Confirm overruns in fresh processes. Like the benchmark's within-process
    # repeats, use the best observed cost, not a higher ceiling.
    for name in budget_failures(initial, limits, legacy):
        if name not in initial:
            continue
        print(f"Confirming budget overrun: {name}", flush=True)
        retry_unit, raw = calls.run("sympy_bela", 20000, 7, only=name)
        if retry_unit != unit:
            raise RuntimeError("native-call measurement backend changed during retry")
        retries[name] = calls.budget_units(raw)[name]
    measured = initial | {
        name: min(initial[name], cost) for name, cost in retries.items()
    }
    return {
        "unit": unit,
        "initial": initial,
        "retries": retries,
        "measured": measured,
        "violations": list(budget_failures(measured, limits, legacy).values()),
    }


def launch(*args):
    print("+", *args, flush=True)
    return subprocess.run(
        [sys.executable, *args],
        cwd=audit.ROOT,
        env=dict(os.environ, PYTHONHASHSEED="0"),
        check=False,
    ).returncode


def score(name, *args):
    path = OUTPUT / f"{name}.json"
    path.unlink(missing_ok=True)
    code = launch("just/simp_audit.py", "--json", str(path), *args)
    if code not in (0, 1) or not path.is_file():
        raise RuntimeError(f"{name} audit did not produce a report (exit {code})")
    return code, json.loads(path.read_text(encoding="utf-8"))


def main():
    OUTPUT.mkdir(parents=True, exist_ok=True)
    policy = json.loads(POLICY.read_text(encoding="utf-8"))
    failures = []
    code = launch(
        "-m",
        "pytest",
        "-q",
        "tests/py/ext/test_full_simplify.py",
        "tests/py/tooling/corpora/test_simp_audit.py",
    )
    if code:
        failures.append("targeted FullSimplify/referee tests failed")
    code, stress = score("stress")
    native = stress["engines"]["Native"]
    if code or any(row["status"] != "pass" for row in native["cases"]):
        failures.append(
            "stress audit failed (check ball outcomes and dialect size ceilings)"
        )
    for category, minimums in policy["stress_minimums"].items():
        for metric, minimum in minimums.items():
            if native["summary"][category][metric] < minimum:
                failures.append(f"stress {category}: {metric} fell below {minimum}")
    code, holdout = score("held-out", "--held-out")
    if code:
        failures.append(
            "held-out audit reported an error, counterexample, or floor violation"
        )
    failures.extend(holdout_failures(holdout, policy))
    # Use the same measurement, calibration and checked-in limits as bench-calls.
    print("Measuring native-call budgets", flush=True)
    limits = json.loads(calls.BUDGET.read_text(encoding="utf-8"))
    budgets = measure_budgets(limits, policy["legacy_call_ceilings"])
    failures.extend(budgets["violations"])
    (OUTPUT / "native-call-budgets.json").write_text(
        json.dumps(budgets, indent=2) + "\n", encoding="utf-8"
    )
    for failure in failures:
        print(f"REJECT: {failure}")
    if not failures:
        print("PASS: rule-pack judge")
    print(f"Reports: {OUTPUT.relative_to(audit.ROOT)}")
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
