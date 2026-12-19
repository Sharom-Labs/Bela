"""Offline issue generation and acceptance-policy checks; no native build."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just/contributing"))

import issue_checks as checks
import issue_inputs as inputs
import issue_native
import issue_suite
import issues


def test_seed_has_bounded_unique_targets_and_acceptance(tmp_path):
    rows = issues.generate(issues.load(issues.MEASUREMENTS), tmp_path, 225)
    assert 150 <= len(rows) <= 225
    assert sum(r.ready for r in rows) > len(rows) / 2
    # SymPy-suite clusters drop out once every node is on the passing list,
    # so "sympy" is expected only while some measured cluster still fails.
    passing = issues.entries(issues.ROOT / "tests/py/sympy_suite_passing.txt")
    open_sympy = any(
        d.source == "sympy" and not set(issues.suite_nodes(r)) <= passing
        for d, r in issues.rows(issues.load(issues.MEASUREMENTS))
    )
    assert {r.source for r in rows} == {
        "checker",
        "native",
        "ode",
        "parity",
        "rubi",
        "simplify",
    } | ({"sympy"} if open_sympy else set())
    names = issues.load(tmp_path / "generated.json")
    assert len(set(names)) == len(rows)
    assert sum(r.source == "parity" for r in rows) == 5
    for row, name in zip(rows, names, strict=True):
        text = (tmp_path / name).read_text(encoding="utf-8")
        for required in (
            row.label,
            "size:small",
            "## Reproducer or target",
            f"just issue-check {row.id}",
            "just issue-checker-gate",
            "just issue-budget-check",
            "zero wrong",
        ):
            assert required in text
    snapshots = {p.name: p.read_bytes() for p in tmp_path.iterdir()}
    issues.generate(issues.load(issues.MEASUREMENTS), tmp_path, 225)
    assert {p.name: p.read_bytes() for p in tmp_path.iterdir()} == snapshots


def test_exact_duplicates_dedupe_and_stale_generated_files_are_removed(tmp_path):
    rows = issues.load(issues.MEASUREMENTS)["parity"]
    assert len(issues.generate({"parity": [*rows, rows[0]]}, tmp_path, 225)) == 5
    keep = tmp_path / "my-notes.md"
    keep.touch()
    assert len(issues.generate({"parity": rows}, tmp_path, 1)) == 1
    assert keep.exists()
    assert len(list(tmp_path.glob("parity-*.md"))) == 1
    with pytest.raises(ValueError, match="conflicting measurements"):
        issues.generate(
            {"parity": [rows[0], {**rows[0], "case": "conflict"}]}, tmp_path, 225
        )


def test_refresh_selects_observed_failures_and_filters_skips():
    r = {"status": "pass", "ms": 6}
    f = {"status": "failure", "detail": "AssertionError"}
    actual = list(
        inputs.paired_suite_rows(
            {
                "core/tests/test_x.py": {
                    "reference": {
                        "test_a": r,
                        "test_b": r,
                        "test_c": {**r, "ms": 1500},
                        "test_d": {**r, "status": "skipped"},
                        "test_e": r,
                    },
                    "redirected": {
                        "test_a": f,
                        "test_b": f,
                        "test_c": f,
                        "test_d": f,
                        "test_e": {"status": "pass"},
                    },
                }
            }
        )
    )
    assert len(actual) == 1
    assert issues.suite_nodes(actual[0]) == [
        "core/tests/test_x.py::test_a",
        "core/tests/test_x.py::test_b",
    ]
    with pytest.raises(ValueError, match="development"):
        list(inputs.simplify_rows({}, {"split": "held-out"}))


def test_rubi_uses_indices_not_counts():
    row = {
        "tests_sha256": "fixture",
        "processed": 4,
        "positive_bits": "BQ==",
        "verified": 2,
        "index": 3,
    }
    report = {
        "tests_sha256": "fixture",
        "processed": 4,
        "wrong": 0,
        "unverified": 0,
        "timeouts": 0,
        "positive_indices": [0, 2, 3],
        "verified_real_and_complex": 3,
    }
    checks.rubi_indices(row, report)
    with pytest.raises(ValueError, match=r"indices not verified: \[2\]"):
        checks.rubi_indices(row, {**report, "positive_indices": [0, 1, 3]})
    with pytest.raises(ValueError, match="zero wrong"):
        checks.rubi_indices(row, {**report, "wrong": 1})
    with pytest.raises(ValueError, match="fixture changed"):
        checks.rubi_indices(row, {**report, "tests_sha256": "changed"})


def test_suite_inventory_diffs_the_passing_list(tmp_path):
    upstream = tmp_path / "core/tests"
    upstream.mkdir(parents=True)
    known = next(
        x
        for x in issues.entries(issues.ROOT / "tests/py/sympy_suite_passing.txt")
        if x.startswith("core/tests/test_arit.py::") and "[" not in x
    ).split("::")[-1]
    (upstream / "test_arit.py").write_text(
        f"def {known}(): pass\ndef test_fresh(): pass\ndef test_with_fixture(fixture): pass\n",
        encoding="utf-8",
    )
    assert issue_suite.discover(tmp_path, 4)[0] == {
        "core/tests/test_arit.py": ["test_fresh"]
    }


def test_checker_gate_delegates_when_available(monkeypatch):
    from subprocess import CompletedProcess

    calls = []

    def run(*cmd, **kwargs):
        calls.append(cmd)
        return CompletedProcess(cmd, 0, stdout="checker-gate unrelated")

    monkeypatch.setattr(checks, "run", run)
    checks.gate()
    assert calls == [("just", "--summary"), ("just", "checker-gate")]


def test_reviewed_native_reference_transcript_detects_changed_result():
    row = {
        "target": "sympy.core.expr.Expr.as_coefficients_dict",
        "setup": ["from sympy import Symbol", "x = Symbol('x')"],
        "call": "dict((2*x).as_coefficients_dict())",
        "expected": "{x: 2}",
    }
    issue_native.oracle(row, "sympy")
    with pytest.raises(ValueError, match="transcript mismatch"):
        issue_native.oracle({**row, "expected": "{x: 9}"}, "sympy")
    assert (
        issue_native.translated(row["setup"][0], "sympy_bela")
        == "from sympy_bela.sympy import Symbol"
    )


def test_no_overlapping_sympy_clusters(tmp_path):
    f = "fictional/tests/test_example.py"
    a = {"name": "test_alpha", "failure": "AssertionError"}
    b = {"name": "test_beta", "failure": "AssertionError"}
    with pytest.raises(ValueError, match="overlapping SymPy issue clusters"):
        issues.generate(
            {"sympy": [{"file": f, "tests": [a]}, {"file": f, "tests": [b, a]}]},
            tmp_path,
            225,
        )
