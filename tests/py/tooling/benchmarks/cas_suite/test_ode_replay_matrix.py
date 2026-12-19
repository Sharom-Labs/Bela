import json

import pytest

from just.benchmarks.cas_suite.ode_replay_matrix import candidate_digest, join


def test_matrix_checks_complete_cohort_and_source_identity(tmp_path):
    def ledger(name, *rows):
        path = tmp_path / name
        path.write_text("".join(json.dumps(row) + "\n" for row in rows))
        return path

    base = dict(id=1, engine="sympy_bela", source_sha256="hash", **{"class": "linear"})
    compat = dict(
        base, solve={"returned": True, "candidate_srepr": "same", "formal_series": True}
    )
    reference = dict(compat, engine="sympy")
    c_check = dict(base, verdict="refuted", candidate_sha256=candidate_digest(compat))
    r_check = dict(c_check, engine="sympy")
    n_check = dict(c_check, verdict="residual-zero", mode="native")
    review = {"1": "refuted", "2": "unverified"}
    paths = [
        ledger("compat", compat, reference),
        ledger("native", dict(compat, mode="native")),
        ledger("compat_check", c_check, r_check),
        ledger("native_check", n_check),
    ]
    (result,) = join(review, *paths)
    assert result["compat_matches_pinned_srepr"] is True
    assert result["compat_form"] == "jet"
    assert result["native"]["verdict"] == "residual-zero"
    with pytest.raises(ValueError, match="does not cover"):
        list(join({"1": "refuted", "2": "refuted"}, *paths))
    paths[-1] = ledger("native_check", dict(n_check, mode=None))
    with pytest.raises(ValueError, match="solve/check dialect mismatch"):
        list(join(review, *paths))
    paths[-1] = ledger("native_check", dict(n_check, source_sha256="wrong"))
    with pytest.raises(ValueError, match="source mismatch"):
        list(join(review, *paths))
    paths[-1] = ledger("native_check", dict(n_check, candidate_sha256="other result"))
    with pytest.raises(ValueError, match="candidate digest missing or mismatched"):
        list(join(review, *paths))
    paths[-1] = ledger(
        "native_check", {k: v for k, v in n_check.items() if k != "candidate_sha256"}
    )
    with pytest.raises(ValueError, match="candidate digest missing or mismatched"):
        list(join(review, *paths))


def test_panel_fails_on_refutation_abstention_or_missing_row():
    from just.benchmarks.cas_suite.ode_ordinary_panel import verify_panel

    expected = {1: "digest1", 2: "digest2"}
    first = {"engine": "sympy_bela", "source_sha256": "digest1", "verdict": "residual-zero"}
    second = dict(first, source_sha256="digest2")
    verify_panel(expected, {1: first, 2: second})
    with pytest.raises(ValueError, match="does not cover"):
        verify_panel(expected, {1: first})
    with pytest.raises(ValueError, match="identity mismatch: 2"):
        verify_panel(expected, {1: first, 2: dict(second, mode="native")})
    with pytest.raises(ValueError, match="1: unsupported, 2: refuted"):
        verify_panel(
            expected,
            {1: dict(first, verdict="unsupported"), 2: dict(second, verdict="refuted")},
        )


def test_nonjet_followup_matches_identity_and_preserves_abstentions():
    from just.benchmarks.cas_suite.ode_nonjet_followup import compare

    row = {
        "source_sha256": "same",
        "compat_form": "non-jet",
        "compat": {"verdict": "refuted"},
        "native": {"verdict": "residual-zero"},
    }
    baseline = {1: row, 2: dict(row, compat_form="jet")}
    check = {"engine": "sympy_bela", "source_sha256": "same", "verdict": "unsupported"}
    assert compare(baseline, {1: check}) == {("refuted", "unsupported"): 1}
    assert compare(baseline, {1: dict(check, mode="native")}, native=True) == {
        ("residual-zero", "unsupported"): 1
    }
    with pytest.raises(ValueError, match="does not cover"):
        compare(baseline, {1: check, 2: check})
    for wrong in (dict(check, mode="native"), dict(check, source_sha256="other")):
        with pytest.raises(ValueError, match="identity mismatch"):
            compare(baseline, {1: wrong})


def test_cohort_followup_checks_the_candidate_and_does_not_credit_nonreturns():
    from just.benchmarks.cas_suite.ode_cohort_followup import compare

    baseline = {
        1: {
            "source_sha256": "source",
            "compat_form": "jet",
            "compat": {"verdict": "refuted"},
        }
    }
    row = {
        "engine": "sympy_bela",
        "source_sha256": "source",
        "solve": {"returned": True, "candidate_srepr": "curve"},
    }
    check = {
        "engine": "sympy_bela",
        "source_sha256": "source",
        "candidate_sha256": candidate_digest(row),
        "verdict": "residual-zero",
    }
    assert compare(baseline, {1: row}, {1: check}) == {
        ("jet", "refuted", "residual-zero"): 1
    }
    with pytest.raises(ValueError, match="candidate mismatch"):
        compare(baseline, {1: row}, {1: dict(check, candidate_sha256="stale")})
    with pytest.raises(ValueError, match="does not cover"):
        compare(baseline, {1: row}, {})
    with pytest.raises(ValueError, match="identity mismatch"):
        compare(baseline, {1: row}, {1: dict(check, mode="native")})
    no_result = dict(row, solve={"returned": False, "status": "timeout"})
    with pytest.raises(ValueError, match="invalid follow-up verdict"):
        compare(baseline, {1: no_result}, {1: dict(check, candidate_sha256=None)})
    assert compare(
        baseline,
        {1: no_result},
        {1: dict(check, candidate_sha256=None, verdict="not-returned")},
    ) == {("jet", "refuted", "not-returned"): 1}


def test_repair_gate_requires_verified_returns_or_the_exact_reviewed_rejection():
    from just.benchmarks.cas_suite.ode_cohort_followup import unverified_occurrences

    def failures(i, verdict, status, error=None):
        return unverified_occurrences(
            {i: {"solve": {"status": status, "error": error}}},
            {i: {"verdict": verdict}},
        )

    anchor_error = "ValueError: Initial data are inconsistent with the original ODE at the singular anchor"
    pole_error = "NotImplementedError: No verified branches from the factorable method"
    assert not failures(10344, "not-returned", "error", anchor_error)
    assert not failures(20749, "not-returned", "error", pole_error)
    assert not failures(20749, "residual-zero", "verified")
    assert failures(10344, "residual-zero", "verified")
    assert failures(20749, "not-returned", "timeout", pole_error)
    assert failures(20749, "not-returned", "error", "ValueError: other failure")
    assert failures(18752, "unsupported", "unverified") == {18752: "unsupported"}
    assert failures(1742, "refuted", "wrong") == {1742: "refuted"}
