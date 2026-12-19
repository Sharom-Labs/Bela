"""Small test-quick sample of the full ODE verifier mutation audit."""

import pytest
import sympy

from just.benchmarks.cas_suite.ode_mutations import POSITIVE, cases, verdict


def mutations():
    for k in (2, 37):
        for case in cases(k, sympy):
            yield pytest.param(k, *case, id=f"{case[0]}-{k}")


@pytest.mark.parametrize("seed,kind,ode,func,ics,control,mutant", mutations())
def test_wrong_answer_is_not_verified(seed, kind, ode, func, ics, control, mutant):
    def check(answer):
        return verdict(ode, func, ics, answer, sympy, seed=seed)

    assert check(mutant) not in POSITIVE
    status = check(control)
    if kind in {"drop-piecewise-arm", "omit-singular-solution"}:
        assert status == "residual_only"
    else:
        assert status in POSITIVE


def test_evidence_envelope_never_accepts_local_checks():
    from just.benchmarks.cas_suite.ode_runner import evidence_envelope

    for status in (
        "residual_only",
        "jet_residual_only",
        "checked_distribution",
        "numeric_only",
        "wrong",
        "error",
    ):
        assert evidence_envelope(status)["evidence"] == "unverified"
        assert not evidence_envelope(status)["refused"]
        assert evidence_envelope(status, verified=True)["refused"]
    for status in POSITIVE:
        assert evidence_envelope(status, verified=True)["evidence"] == "verified"
        assert not evidence_envelope(status, verified=True)["refused"]


def test_jet_cannot_downgrade_a_requested_cutoff_or_move_the_centre():
    from just.benchmarks.cas_suite.ode_series_check import verify_jet

    x = sympy.Symbol("x")
    y = sympy.Function("y")(x)
    c = sympy.Symbol("C1")
    ode = y.diff(x) - 1
    answer = sympy.Eq(y, c + x + sympy.O(x**4))
    assert (
        verify_jet(ode, answer, y, {}, sympy, requested_n=4)["verdict"] == "checked_jet"
    )
    for obligation in ({"requested_n": 5}, {"requested_centre": 1}):
        assert (
            verify_jet(ode, answer, y, {}, sympy, **obligation)["verdict"] == "unknown"
        )


def test_verified_replay_does_not_expose_unverified_candidate():
    from just.benchmarks.cas_suite.ode_runner import evidence_row

    solve = {"returned": True, "candidate_str": "candidate"}
    checks = {"symbolic": {"residual_text": "containing candidate"}}
    normal = evidence_row(solve, checks, "symbolic_only")
    assert normal["evidence"] == "unverified" and normal["solve"] == solve
    strict = evidence_row(solve, checks, "symbolic_only", verified=True)
    assert strict["status"] == "refused" and not strict["solve"]["returned"]
    assert "candidate" not in repr(strict)
    assert evidence_row(solve, checks, "checked_jet", verified=True)["solve"] == solve
