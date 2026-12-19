"""Checks for the offline simplification scorer (not the simplifier)."""

import sys
from fractions import Fraction
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))
import simp_audit as audit


def test_residual_outcomes():
    tol = audit.TOLERANCE
    assert audit.classify((-tol, tol)) == "pass"
    assert audit.classify((-2 * tol, tol)) == "unverified"
    assert audit.classify((tol / 2, tol)) == "wrong"
    assert audit.classify((-tol, -tol / 2)) == "wrong"


@pytest.fixture
def ball():
    if not audit.ORACLE.is_file():
        pytest.skip("run just simp-audit-oracle to build the ball referee")
    with audit.BallOracle(audit.ORACLE) as oracle:
        yield oracle


@pytest.fixture
def sp():
    # A spawned deadline worker imports this file but uses neither CAS.
    import sympy

    return sympy


def test_branch_error_has_certified_counterexample(ball, sp):
    x = sp.Symbol("x", real=True)
    point = {"x": Fraction(1)}
    correct = sp.Piecewise((3, sp.Eq(x, 1)), ((x**2 - 1) / (x - 1), True))
    tokens = audit.encode(ball, correct, point)
    assert audit.judge(ball, tokens, correct, point)[0] == "pass"
    assert audit.judge(ball, tokens, x + 1, point)[0] == "wrong"
    assert audit.judge(ball, tokens, sp.nan, point)[0] == "wrong"
    assert audit.judge(ball, tokens, sp.erf(x), point)[0] == "unverified"


def test_assumption_error_detected_without_cas_substitution(ball, sp):
    x = sp.Symbol("x", real=True)
    point = {"x": Fraction(-3, 2)}
    tokens = audit.encode(ball, sp.Abs(x), point)
    assert audit.judge(ball, tokens, x, point)[0] == "wrong"
    # Changing a function's arity must not accidentally verify it as ln(x).
    assert (
        audit.judge(ball, tokens, sp.log(-x, 2, evaluate=False), point)[0]
        == "unverified"
    )


def test_wrong_simplification_cannot_earn_size_credit(ball, monkeypatch, sp):
    case = next(c for c in audit.load_cases() if c.id == "piecewise-branch-guard")
    monkeypatch.setattr(sp, "simplify", lambda expr: next(iter(expr.free_symbols)) + 1)
    row = audit.run_case(sp, case, ball, repeats=1)
    assert row["status"] == "wrong"
    assert [issue["point"] for issue in row["issues"]] == [{"x": "1"}]
    assert audit.summary([row])["target_size_hits"] == 0


def deadline_worker(channel, _engine, _repeats):
    from threading import Event

    with channel:
        channel.send(None)
        for case_id in iter(channel.recv, None):
            if case_id == "pythagorean":
                Event().wait()  # Block permanently; only a new worker can answer.
            channel.send({"status": "unverified", "samples": 1})


@pytest.mark.slow
def test_timeout_kills_worker_and_next_case_runs():
    cases = audit.load_cases()[:2]
    rows = list(audit.run_engine("test", cases, 1, 0.25, target=deadline_worker))
    assert [row["status"] for row in rows] == ["timeout", "unverified"]
    assert [row["id"] for row in rows] == [case.id for case in cases]
    assert audit.summary(rows)["timeouts"] == 1
    assert audit.summary(rows)["target_size_hits"] == 0


def test_stress_corpus_is_balanced_and_unique():
    from collections import Counter

    cases = audit.load_cases()
    assert len({case.id for case in cases}) == len(cases) >= 300
    assert len({case.expression for case in cases}) == len(cases)
    assert min(Counter(case.category for case in cases).values()) >= 40
    for case in cases:
        for point in case.points:
            assert len(point) == len(case.variables)
            for variable, value in zip(
                case.variables, map(Fraction, point), strict=True
            ):
                if variable in "pqn":
                    assert value > 0
                if variable == "n":
                    assert value.denominator == 1


def test_floor_guard_checks_each_case_not_only_total_hits():
    dialect = [{"id": "a", "status": "pass", "result_size": 4}]
    assert audit.floor_violations(dialect, [{**dialect[0], "result_size": 3}]) == []
    assert audit.floor_violations(dialect, [{**dialect[0], "result_size": 5}]) == ["a"]
    assert audit.floor_violations(dialect, [{"id": "a", "status": "unverified"}]) == [
        "a"
    ]


def test_holdout_manifest_contains_unique_nontraining_sources(sp):
    from mine_simp_holdout import OPS, alpha_key

    _, version, cases = audit.load_holdout()
    assert version == "1.14.0"
    assert len(cases) >= 200
    assert {c.category for c in cases} == OPS
    assert {c.kind for c in cases} == {"docstring", "test"}
    by_key = {}
    for c in cases:
        by_key.setdefault(alpha_key(audit.compile_case(sp, c)[0]), []).append(c.id)
    # Upstream tests both Pow(E, x) and exp(x); the fixture constructor folds
    # them to the same form. Keep both frozen cases, and pin the sole collision.
    assert [ids for ids in by_key.values() if len(ids) > 1] == [
        ["sympy-043", "sympy-044"]
    ]
    keys = set(by_key)
    assert not keys.intersection(
        alpha_key(audit.compile_case(sp, c)[0]) for c in audit.load_cases()
    )


def test_holdout_policy_rejects_new_failure_and_lost_hits():
    from judge_rule_packs import holdout_failures

    policy = {
        "holdout_sha256": "fixture",
        "holdout_native": {
            "a": {"size_hit": True, "exact_hit": True},
            "b": {},
        },
    }
    a = {
        "id": "a",
        "status": "pass",
        "result_size": 2,
        "target_size": 2,
        "exact_target": True,
    }
    b = {
        "id": "b",
        "status": "pass",
        "result_size": 5,
        "target_size": 4,
        "exact_target": False,
    }
    report = {
        "holdout_sha256": "fixture",
        "native_floor_violations": [],
        "engines": {"Native": {"cases": [a, b]}},
    }
    assert not holdout_failures(report, policy)
    a.update(result_size=3, exact_target=False)
    b["status"] = "wrong"
    assert len(holdout_failures(report, policy)) == 3
    report["holdout_sha256"] = "changed"
    assert holdout_failures(report, policy) == ["the frozen holdout digest changed"]


def test_budget_policy_rejects_missing_and_unbounded_legacy_regressions():
    from judge_rule_packs import budget_failures

    official = {"old": 10, "healthy": 20}
    legacy = {"old": 30}
    assert not budget_failures({"old": 30.04, "healthy": 20}, official, legacy)
    assert len(budget_failures({"old": 31}, official, legacy)) == 2


def test_native_call_judge_retries_only_measured_overruns(monkeypatch):
    import judge_rule_packs as judge

    reruns = []

    def run(engine, number, repeat, only=None):
        assert (engine, number, repeat) == ("sympy_bela", 20000, 7)
        if only is None:
            return "instr", {"jitter": 11, "persistent": 12, "ok": 8}
        reruns.append(only)
        return "instr", {only: 9 if only == "jitter" else 13}

    monkeypatch.setattr(judge.calls, "run", run)
    monkeypatch.setattr(judge.calls, "budget_units", lambda raw: raw)
    report = judge.measure_budgets(
        dict.fromkeys(("jitter", "persistent", "ok", "absent"), 10), {}
    )
    assert reruns == ["jitter", "persistent"]
    assert report["measured"] == {"jitter": 9, "persistent": 12, "ok": 8}
    assert report["violations"] == [
        "persistent: 12.0 > 10.0 calibrated call units",
        "missing native-call measurement: absent",
    ]


def test_exact_floor_cannot_trade_matches_between_cases():
    def row(key, exact):
        return {"id": key, "status": "pass", "exact_target": exact}

    dialect = [row("a", True), row("b", False)]
    assert audit.exact_floor_violations(dialect, [row("a", False), row("b", True)]) == [
        "a"
    ]


def test_obfuscation_manifest_is_the_frozen_seeded_output():
    from collections import Counter

    from generate_simp_obfuscation import generate

    _, _, cases = audit.load_holdout(audit.OBFUSCATION)
    assert [vars(c) for c in cases] == generate()
    assert Counter(c.kind for c in cases) == {"synthetic": 336, "egg": 5}
    assert len({(c.expression, tuple(c.variables)) for c in cases}) == len(cases)
