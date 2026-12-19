"""Structured native-check campaigns use the same table codec and runner."""

import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_checked_grammar import FAMILIES, OPS, case
from just.fuzzing._fuzz_run import Driver
from just.fuzzing._fuzz_table import call_source, decode_case
from just.verification import checker_gate

POSITIVE = {"proven-by-exact-check", "certified-at-points"}


def test_structured_cases_cover_each_operation_and_family():
    rows = [case(101, i) for i in range(len(OPS) * len(FAMILIES))]
    assert {(r["op"][1:], r["grammar"]) for r in rows} == {
        (op, family) for op in OPS for family in FAMILIES
    }
    assert len({call_source(r["desc"]) for r in rows}) == len(rows)
    for i, row in enumerate(rows):
        assert row == case(101, i) == json.loads(json.dumps(row))
        assert decode_case(row["desc"])[0] == row["op"][1:]


def test_fuzzer_checks_generated_and_reviewed_results_without_reference(tmp_path):
    # The subject-only campaign must work with no importable reference CAS.
    (tmp_path / "sympy.py").write_text(
        'raise ImportError("reference CAS not installed")\n', encoding="utf-8"
    )
    env = dict(os.environ, PYTHONPATH=os.pathsep.join((str(tmp_path), str(ROOT))))
    env.pop("BELA_FUZZ_BACKEND", None)
    seen = set()
    sampled = set()
    driver = Driver(5, env=env, subject_only=True)
    try:
        for i in range(len(OPS) * len(FAMILIES)):
            row = case(101, i)
            report = driver.run(i, row, sides=("sympy_bela",))
            verdict = report["result_check"]
            assert isinstance(verdict, dict), report
            if verdict["kind"] in POSITIVE:
                seen.add((row["op"][1:], row["grammar"]))

        # Also cover the checker-gate search on its original per-case budget.
        # Reuse the worker: the cases don't rely on a cold worker import.
        driver.timeout = 4
        for i, row in enumerate(checker_gate.cases(12)):
            op = row["op"]
            if op not in sampled:
                report = driver.run(i, row, sides=("sympy_bela",))
                if (report.get("result_check") or {}).get("kind") in POSITIVE:
                    sampled.add(op)
    finally:
        driver.close()
    assert {op for op, _ in seen} == set(OPS)
    assert {family for _, family in seen} == set(FAMILIES)
    assert sampled == {"@" + op for op in checker_gate.OPS}
