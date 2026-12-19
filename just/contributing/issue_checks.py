# /// script
# requires-python = ">=3.12"
# ///
"""Scoped acceptance commands for issue drafts, never a publisher."""

import argparse
import ast
import base64
import json
import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

from issues import MEASUREMENTS, ROOT, entries, load, regression, rows, suite_nodes

# The dedicated reviewed checker gate lives on a separate queued branch. Use
# the named, bounded correctness checks on main until that recipe is present.
MAIN_CHECKS = (
    "tests/py/solvers/ode/test_shared_checkodesol.py",
    "tests/py/series/test_verified_limit_fixes.py",
)


def run(*cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, check=True, **kw)


def project_python(*args):
    run("uv", "run", "--offline", "--no-sync", "python", *args)


def pytest(*args):
    run("just", "build-ext")
    project_python(
        "just/slots.py",
        "-n",
        "1",
        "--",
        "uv",
        "run",
        "--offline",
        "--no-sync",
        "python",
        "-m",
        "pytest",
        "-q",
        *args,
    )


def gate():
    recipes = run("just", "--summary", capture_output=True, text=True).stdout.split()
    if "checker-gate" in recipes:
        run("just", "checker-gate")
    else:
        print(
            "On pre-checker-gate main: running the bounded named correctness controls.",
            flush=True,
        )
        pytest(*MAIN_CHECKS)


def case_labels(source):
    for node in ast.parse(source).body:
        if (
            isinstance(node, ast.Assign)
            and isinstance(node.value, ast.Dict)
            and any(isinstance(t, ast.Name) and t.id == "CASES" for t in node.targets)
        ):
            return {ast.literal_eval(k) for k in node.value.keys}
    raise ValueError("could not read call benchmark labels")


def check_budget():
    # Compare against the review base, including changes already committed.
    start = (
        os.environ.get("BELA_ISSUE_BASE")
        or run(
            "git", "merge-base", "HEAD", "main", capture_output=True, text=True
        ).stdout.strip()
    )
    base = run(
        "git", "show", f"{start}:bench/native_call_budget.json", capture_output=True
    ).stdout
    before = json.loads(base)
    after = load(ROOT / "bench/native_call_budget.json")
    if set(after) != set(before) or any(after[k] > before[k] for k in before):
        raise ValueError("call-budget labels changed or ceilings were raised")
    benchmark = "just/benchmarks/bench_native_calls.py"
    old_source = run("git", "show", f"{start}:{benchmark}", capture_output=True).stdout
    if case_labels((ROOT / benchmark).read_bytes()) - case_labels(old_source):
        raise ValueError("new measured call labels")
    run("just", "bench-calls", "--check")


def rubi_indices(r, report):
    if (
        report["tests_sha256"] != r["tests_sha256"]
        or report["processed"] != r["processed"]
    ):
        raise ValueError("Rubi fixture changed; re-measure before comparing indices")
    if any(report[k] for k in ("wrong", "unverified", "timeouts")):
        raise ValueError(
            "Rubi verification did not return zero wrong/unverified/timeouts"
        )
    positive = set(report["positive_indices"])
    if "arb_records" in report:
        proof = load(ROOT / report["arb_records"])
        if any(proof[k] != report[k] for k in ("rules_sha256", "tests_sha256")):
            raise ValueError("referee proof does not match this verification run")
        positive.update(
            r["index"] for r in proof["cases"] if r["verdict"]["status"] == "right"
        )
    if len(positive) != report["verified_real_and_complex"] or not positive <= set(
        range(r["processed"])
    ):
        raise ValueError("invalid verified index set")
    bits = base64.b64decode(r["positive_bits"], validate=True)
    if (
        len(bits) != (r["processed"] + 7) // 8
        or sum(b.bit_count() for b in bits) != r["verified"]
    ):
        raise ValueError("invalid historical positive bitmap")
    required = {i for i in range(r["processed"]) if bits[i // 8] >> (i % 8) & 1}
    lost = (required | {r["index"]}) - positive
    if lost:
        raise ValueError(f"required indices not verified: {sorted(lost)}")


def parity_case(r):
    from just.capi import gen_capi_native_tests
    from just.native import _native_cases, native_parity

    for fixture in gen_capi_native_tests.CASES + _native_cases.CASES:
        if native_parity.case_key(fixture) == r["case"]:
            outcome = native_parity.case_outcomes(*fixture)
            if outcome is None or outcome[0] != outcome[1]:
                raise ValueError(
                    f"missing comparison or divergent outcomes: {outcome!r}"
                )
            print(f"Passed {r['case']}")
            return
    raise ValueError(f"parity fixture not found: {r['case']}")


def suite_case(r):
    import sympy
    from issue_suite import GUARD, node_report

    from bench import sympy_suite

    if sympy.__version__ != "1.14.0":
        raise ValueError("expected the pinned upstream SymPy 1.14.0")
    nodes = suite_nodes(r)
    names = [n.split("::")[-1] for n in nodes]
    from just import slots

    with slots.allot(1, "Issue parity pytest"):
        for reference in (True, False):
            result = node_report(nodes, reference=reference)
            if any(result[n]["status"] != "pass" for n in names):
                raise ValueError(
                    f"{'upstream' if reference else 'redirected'} pytest: {result}"
                )
    file = r["file"]
    report = sympy_suite.run_files([file], jobs=1, selected={file: names})
    if any(report[file].get(n) != "pass" for n in names):
        raise ValueError(f"function-suite guard cannot pass the nodes: {report[file]}")
    missing = set(nodes) - entries(GUARD)
    if missing:
        raise ValueError(f"append these passing nodes to the guard: {sorted(missing)}")
    print(
        "Passed named upstream and redirected pytest nodes, with guard coverage:",
        *nodes,
    )


def check_native(d, r, measurement_path):
    run("just", "build-ext")
    project_python(
        "just/slots.py",
        "-n",
        "1",
        "--",
        "uv",
        "run",
        "--offline",
        "--no-sync",
        "python",
        __file__,
        "--measurements",
        measurement_path,
        "native-case",
        d.id,
    )
    with TemporaryDirectory(prefix="bela-issue-") as tmp:
        report = Path(tmp) / "coverage.json"
        run(
            "uv",
            "run",
            "--offline",
            "just/native/native_coverage.py",
            "--check",
            "--json",
            report,
        )
        if not load(report)["targets"].get(r["target"], {}).get("op"):
            raise ValueError(f"{r['target']} is still not shared-native")
        files = [
            ROOT / "tests/native_coverage.txt",
            *(ROOT / "tests/native_coverage").glob("*.txt"),
        ]
        if not any(r["target"] in entries(p) for p in files):
            raise ValueError(
                f"{r['target']} must also be added to the append-only guard"
            )


def check(d, r, measurement_path):
    if d.source == "sympy":
        run("just", "build-ext")
        project_python(__file__, "--measurements", measurement_path, "suite-case", d.id)
    elif d.source == "native":
        check_native(d, r, measurement_path)
    elif d.source == "parity":
        run("just", "build-ext")
        env = {**os.environ}
        env.pop("PYTHONHASHSEED", None)
        for _ in range(3):
            run(
                sys.executable,
                "just/slots.py",
                "-n",
                "1",
                "--",
                "uv",
                "run",
                "--offline",
                "--no-sync",
                "python",
                __file__,
                "--measurements",
                measurement_path,
                "parity-case",
                d.id,
                env=env,
            )
    elif d.source == "rubi":
        raise ValueError("Rubi was removed from bela; its issue checks cannot run")
    else:
        with TemporaryDirectory(prefix="bela-issue-") as tmp:
            junit = Path(tmp) / "pytest.xml"
            pytest(regression(d) + "::test_issue_target", "--junitxml", junit)
            cases = ElementTree.parse(junit).findall(".//testcase")
            if not cases or any(
                c.tag in {"skipped", "failure", "error"} for case in cases for c in case
            ):
                raise ValueError("named regression must pass, not skip or xfail")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--measurements", type=Path, default=MEASUREMENTS)
    parser.add_argument(
        "mode",
        choices=("check", "gate", "budget", "parity-case", "suite-case", "native-case"),
    )
    parser.add_argument("id", nargs="?")
    a = parser.parse_args()
    os.environ.update(UV_OFFLINE="1", CARGO_NET_OFFLINE="true")
    sys.path[:0] = [str(ROOT), str(ROOT / "just")]
    try:
        if a.mode == "gate":
            gate()
        elif a.mode == "budget":
            check_budget()
        else:
            ds = [(d, r) for d, r in rows(load(a.measurements)) if d.id == a.id]
            if not ds or any(item != ds[0] for item in ds[1:]):
                raise ValueError(f"missing or conflicting issue id: {a.id}")
            d, r = ds[0]
            if a.mode == "parity-case" and d.source == "parity":
                parity_case(r)
            elif a.mode == "suite-case" and d.source == "sympy":
                suite_case(r)
            elif a.mode == "native-case" and d.source == "native":
                from issue_native import oracle

                oracle(r, "sympy")
                oracle(r, "sympy_bela")
            elif a.mode == "check":
                check(d, r, a.measurements.resolve())
            else:
                raise ValueError("wrong acceptance mode for the source")
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"issue acceptance: {exc}\n")


if __name__ == "__main__":
    main()
