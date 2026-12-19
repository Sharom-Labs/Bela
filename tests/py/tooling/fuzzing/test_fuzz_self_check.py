"""Synthetic wrong answers must fail even when both CASes agree."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S

pytest.importorskip("flint")

from _native_case_types import E, T

from just.fuzzing._fuzz_self_check import finding, run, wrong
from just.fuzzing._fuzz_self_check_math import BITS, Checker

x, y, a = S.symbols("x y a")


@pytest.fixture
def case_factory(monkeypatch):
    from just.fuzzing import _fuzz_table as table

    cases = {}
    monkeypatch.setattr(table, "catalog", lambda: cases)

    def make(op, args, **kwargs):
        rows = cases.setdefault(op, [])
        idx = len(rows)
        rows.append((args, kwargs))
        encoded = [table.encode(v, [i]) for i, v in enumerate(args)]
        kw = {k: table.encode(v, [k]) for k, v in kwargs.items()}
        return {
            "kind": "table",
            "op": "@" + op,
            "desc": ["table", op, idx, encoded, kw],
            "arg": None,
        }

    return make


def check(case, answer, budget=8):
    out = ["ok", S.srepr(answer)]
    return run(case, {"sympy": out, "sympy_bela": out}, budget)


@pytest.mark.parametrize(
    "op",
    [
        "simplify",
        "expand",
        "factor",
        "together",
        "cancel",
        "apart",
        "trigsimp",
        "powsimp",
        "radsimp",
        "nsimplify",
        "Expr.rewrite",
    ],
)
def test_value_preserving_families(case_factory, op):
    c = case_factory(op, [E("(x+1)**2")])
    good = check(c, x**2 + 2 * x + 1)
    assert good["sympy_bela"]["status"] == "passed"
    assert good["sympy_bela"]["checked"] == 20
    bad = check(c, x**2 + 2 * x)
    assert wrong(bad) and bad["sympy_bela"]["witness"]["precision_bits"] >= 334


def _answer_cases():
    for op in ["integrate", "manualintegrate", "heurisch", "risch_integrate"]:
        yield pytest.param(op, [E("2*x"), E("x")], x**2, x, id=op)
    yield pytest.param(
        "integrate",
        [E("x"), (E("x"), 0, 1)],
        S.Rational(1, 2),
        S.Integer(2),
        id="definite_integrate",
    )
    for op in ["solve", "solveset"]:
        good, bad = S.FiniteSet(S.sqrt(2)), S.FiniteSet(S.sqrt(3))
        yield pytest.param(op, [E("x**2-2"), E("x")], good, bad, id=op)
    yield pytest.param(
        "roots", [E("x**2-2"), E("x")], {S.sqrt(2): 1}, {S.sqrt(3): 1}, id="roots"
    )
    yield pytest.param(
        "nonlinsolve",
        [[E("x+y-1"), E("x-y")], [E("x"), E("y")]],
        S.FiniteSet((S.S.Half, S.S.Half)),
        S.FiniteSet((S.S.Zero, S.S.Zero)),
        id="nonlinsolve",
    )
    for op in ["N", "Expr.evalf"]:
        good, bad = S.N(S.pi, 30), S.Float("3.14", 30)
        yield pytest.param(op, [E("pi"), 30], good, bad, id=op)
    # Claimed digits are relative: a wrong claim at low magnitude still fails.
    yield pytest.param(
        "N",
        [E("pi/10**40"), 30],
        S.N(S.pi / 10**40, 30),
        S.Float("3.14e-40", 30),
        id="N_low_magnitude",
    )


@pytest.mark.parametrize(("op", "args", "good", "bad"), _answer_cases())
def test_correct_answer_passes_and_wrong_answer_fails(
    case_factory, op, args, good, bad
):
    c = case_factory(op, args)
    assert check(c, good)["sympy_bela"]["status"] == "passed"
    assert wrong(check(c, bad))


def test_random_sign_parameters_and_complex_points():
    from just.referee._referee import points

    pts = points({x, a}, 20, "self-check", real_first=10)
    assert any(p[a].re < 0 for p in pts) and any(p[a].re > 0 for p in pts)
    assert all(p[x].im == 0 for p in pts[:10])
    assert any(p[x].im != 0 for p in pts[10:])
    assert BITS >= 334


def test_limit_enclosures(case_factory):
    c = case_factory("limit", [E("cos(x)"), E("x"), 0, T("+")])
    assert check(c, S.S.One)["sympy_bela"]["status"] == "passed"
    assert wrong(check(c, S.S.Zero))
    # A point sample of f near zero is NOT proof that its limit is wrong.
    steep = case_factory("limit", [E("10**100*x"), E("x"), 0, T("+")])
    assert not wrong(check(steep, S.S.Zero))


def test_series_order_requires_proof_not_a_bad_ratio(case_factory):
    c = case_factory("series", [E("exp(x)"), E("x"), 0, 4])
    good = 1 + x + x**2 / 2 + x**3 / 6 + S.Order(x**4)
    assert check(c, good)["sympy_bela"]["status"] == "passed"
    bad = check(c, 1 + x + S.Order(x**4))
    assert wrong(bad)
    assert bad["sympy_bela"]["witness"]["degree"] == 2
    # Nearby cancellation can spoil ratios even for a correct series.
    cancellation = case_factory("series", [E("x**4*(1-32*x)"), E("x"), 0, 4])
    assert not wrong(check(cancellation, S.Order(x**4)))


def test_no_findings_for_unsupported_singular_or_inexact(case_factory):
    for src in ("Function('f')(x)", "zoo", "Float('0.1')*x"):
        assert not wrong(check(case_factory("simplify", [E(src)]), x))
    assert not wrong(
        check(case_factory("nsimplify", [E("Float('0.1')")]), S.Rational(1, 9))
    )
    assert not wrong(check(case_factory("powsimp", [E("sqrt(x**2)")], force=True), x))
    assert not wrong(check(case_factory("solveset", [E("x**2+1"), E("x")]), S.EmptySet))


def test_same_wrong_answer_is_a_backlog_finding(case_factory):
    c = case_factory("integrate", [E("2*x"), E("x")])
    certificate = check(c, x)
    out = ["ok", S.srepr(x)]
    f = finding({"case": c, "sympy": out, "sympy_bela": out, "self_check": certificate})
    assert f["flags"] == ["self-check"]
    assert f["sympy_has_same_failure"] and f["sympy_bug_candidate"]
    assert f["self_check"]["sympy_bela"]["witness"]["point"]
    assert json.loads(json.dumps(f))["severity"] == "wrong-result"
    assert "assert call(sympy_bela" not in f["test"]  # no CAS-equality adoption


def test_tiny_proven_difference_and_budget():
    import time

    checker = Checker(time.monotonic() + 5, "tiny")
    from just.referee._referee import precision

    with precision(BITS):
        assert checker.value(S.Rational(1, 10**100), S.S.Zero)["status"] == "wrong"
    with pytest.raises(Exception, match="budget"):
        Checker(0, "expired").guard()


def test_worker_reuses_process_and_restarts_on_self_check_timeout():
    from just.fuzzing._fuzz_run import Driver

    c = {"kind": "expr", "op": "simplify", "desc": ["int", 1], "arg": None}
    d = Driver(timeout=5, self_check_budget=0.000001)
    try:
        r = d.run(0, c)
        assert r["sympy"][0] == r["sympy_bela"][0] == "ok"
        assert r["self_check"] == ["timeout"] and d.proc is None
        d.self_check_budget = 5
        for i in range(2):
            r = d.run(i + 1, c)
            assert not wrong(r["self_check"])
            assert r["self_check"]["sympy_bela"]["status"] == "passed"
        assert d.started == 2  # no extra referee worker, no per-case process
    finally:
        d.close()


def test_same_answer_is_logged_and_replayed(case_factory, monkeypatch, tmp_path):
    from types import SimpleNamespace

    from just.fuzzing import fuzz

    c = case_factory("integrate", [E("2*x"), E("x")])
    out = ["ok", S.srepr(x)]
    certificate = check(c, x)

    class Driver:
        def run(self, *args):
            return {"sympy": out, "sympy_bela": out, "self_check": certificate}

    def serial(items, fn, *args, **kwargs):
        return [fn(Driver(), item) for item in items]

    monkeypatch.setattr(fuzz, "parallel", serial)
    monkeypatch.setattr(fuzz, "case", lambda *a: c)
    args = SimpleNamespace(
        seeds=[0],
        count=1,
        ops=[],
        depth=2,
        kinds=["table"],
        table_ops=["integrate"],
        c_fraction=0,
        time_budget=0,
        timeout=1,
        self_check_budget=1,
        self_check_only=True,
        result_check_only=False,
    )
    log = tmp_path / "findings.jsonl"
    runs, _ = fuzz.campaign(args, 1, log)
    raw = json.loads(log.read_text())
    assert raw["flags"] == ["self-check"] and raw["sympy"] == raw["sympy_bela"]
    assert wrong(runs[0]["self_check"])
    args.replay, args.jobs = log, 1
    assert fuzz.replay(args) == 1  # agreement must not report this as fixed
    f = finding(runs[0])
    fuzz.confirm_self([f], 1, args)
    assert f["reproduces_fresh"]
    assert set(f["self_check_confirmations"]) == set(fuzz.CONFIRM_SEEDS)
    monkeypatch.setattr(
        Driver,
        "run",
        lambda *a: {"sympy": out, "sympy_bela": out, "self_check": {"status": "unknown"}},
    )
    assert fuzz.replay(args) == 2  # undecided, not fixed
    raw["flags"] = []  # an old differential log can expose a NEW self-check bug
    log.write_text(json.dumps(raw) + "\n")
    args.self_check_only = False
    monkeypatch.setattr(
        Driver,
        "run",
        lambda *a: {"sympy": out, "sympy_bela": out, "self_check": certificate},
    )
    assert fuzz.replay(args) == 1


def test_stray_output_cannot_extend_hard_deadline(monkeypatch):
    from just.fuzzing import _fuzz_run as worker

    class Noise:
        def get(self, **kwargs):
            return "not json"

    d = worker.Driver()
    d.lines = Noise()
    ticks = iter([0.0, 0.1, 0.2, 2.0])
    monkeypatch.setattr(worker.time, "monotonic", lambda: next(ticks))
    assert d._next(1) == "hang"


def test_requested_rounding_and_unsafe_rewrites_are_not_bugs(case_factory):
    assert not wrong(check(case_factory("N", [E("10**-100"), 15], chop=True), S.S.Zero))
    assert not wrong(
        check(
            case_factory("nsimplify", [E("pi")], tolerance=S.Rational(1, 10)),
            S.Rational(22, 7),
        )
    )


def test_replay_metadata_does_not_move_witness(case_factory):
    c = case_factory("simplify", [E("x+1")])
    first = check({**c, "seed": 7, "index": 321}, x)
    replay = check(c, x)
    assert first["sympy_bela"]["witness"] == replay["sympy_bela"]["witness"]


def test_known_oracle_outcome_is_not_a_math_allowlist(case_factory):
    c = case_factory("simplify", [E("x+1")])
    # Reconstruct the real SymPy answer rather than treating 'known' as a
    # mathematical value or silently accepting the wrong bela expression.
    cert = run(
        c, {"sympy": ["known", "reviewed bug evidence"], "sympy_bela": ["ok", S.srepr(x)]}, 8
    )
    assert cert["reviewed_sympy_bug"] == "reviewed bug evidence"
    assert cert["sympy_bela"]["status"] == "wrong"
    assert cert["sympy"]["status"] == "passed"


def test_focused_cli_rejects_uncheckable_operations():
    from just.fuzzing import fuzz

    with pytest.raises(SystemExit) as exc:
        fuzz.main(["--self-check-only", "--ops", "@MatrixBase.rank"])
    assert exc.value.code == 2


def test_oracle_uncertainty_is_not_reported_as_oracle_success(case_factory):
    c = case_factory("simplify", [E("x+1")])
    cert = run(c, {"sympy_bela": ["ok", S.srepr(x)], "sympy": ["timeout"]}, 8)
    f = finding(
        {
            "case": c,
            "sympy_bela": ["ok", S.srepr(x)],
            "sympy": ["timeout"],
            "self_check": cert,
        }
    )
    assert f["sympy_has_same_failure"] is None
    assert f["self_check"]["sympy_bela"]["status"] == "wrong"


def test_multiple_antiderivative_variables_use_mixed_derivative(case_factory):
    c = case_factory("integrate", [E("x*y"), E("x"), E("y")])
    assert check(c, x**2 * y**2 / 4)["sympy_bela"]["status"] == "passed"
    assert wrong(check(c, x * y))
    c = case_factory("integrate", [E("x*x"), E("x"), E("y")])
    assert not wrong(check(c, x**3 * y / 3))
    mixed = case_factory("integrate", [E("x*y"), E("x"), (E("y"), 0, 1)])
    assert check(mixed, x**2 / 4)["status"] == "not-applicable"


def test_set_valued_nonlinsolve_coordinates_are_not_scalar_roots(case_factory):
    c = case_factory("nonlinsolve", [[E("x**2-1")], [E("t")]])
    out = check(c, S.FiniteSet((S.EmptySet,)))
    assert not wrong(out)
    assert out["sympy"]["status"] == "unknown"


def test_builtin_exact_scalars_are_checkable(case_factory):
    assert wrong(check(case_factory("simplify", [1]), S.S.Zero))
    assert (
        check(case_factory("integrate", [1, E("x")]), x)["sympy_bela"]["status"] == "passed"
    )


def test_polynomial_series_is_local_not_a_global_branch_identity(case_factory):
    c = case_factory("series", [E("log(exp(x))"), E("x"), 0, 6])
    assert not wrong(check(c, x))
    c = case_factory("series", [E("Abs(x)"), E("x"), 0, 6])
    assert not wrong(check(c, x))  # right-sided branch, not analytic on a disc
    c = case_factory("series", [E("exp(x)"), E("x"), 0, 6])
    assert wrong(check(c, x))
    c = case_factory("series", [E("exp(x)"), E("x"), 0, 6])
    assert not wrong(check(c, 1 + x + S.O(x**2)))  # true, explicitly weaker claim


@pytest.mark.parametrize("center", ["oo", "-oo"])
@pytest.mark.parametrize(
    "expression,answer", [("1/x", 0), ("x/(x+1)", 1), ("1/(x+y)", 0)]
)
def test_finite_limits_at_infinity(case_factory, center, expression, answer):
    c = case_factory("limit", [E(expression), E("x"), E(center), T("+")])
    good = check(c, S.Integer(answer))
    assert good["sympy_bela"]["status"] == "passed"
    bad_answer = S.Integer(answer + 1)
    bad = check(c, bad_answer)
    assert wrong(bad)
    approach = bad["sympy_bela"]["witness"]["approach"]
    assert approach["center"] == center
    assert approach["substitution"] == f"x = {'1' if center == 'oo' else '-1'}/t"
    out = ["ok", S.srepr(bad_answer)]
    report = finding({"case": c, "sympy": out, "sympy_bela": out, "self_check": bad})
    assert report["flags"] == ["self-check"]
    assert report["sympy_has_same_failure"] and report["sympy_bug_candidate"]
    assert json.loads(json.dumps(report))["original"] == c


def test_infinite_limit_never_uses_shell_separation_as_proof(case_factory):
    c = case_factory("limit", [E("1/x"), E("x"), E("oo"), T("-")])
    assert not wrong(check(c, S.S.Zero))
    # An essential singularity in the reciprocal coordinate may be unknown;
    # finite shrinking shells are not a proof that a correct zero limit fails.
    c = case_factory("limit", [E("exp(-x)"), E("x"), E("oo"), T("-")])
    assert not wrong(check(c, S.S.Zero))
    c = case_factory("limit", [E("x"), E("x"), E("oo"), T("-")])
    assert not wrong(check(c, S.oo))


@pytest.mark.parametrize("op", ["N", "Expr.evalf"])
@pytest.mark.parametrize("sign", [-1, 1])
def test_numeric_zero_and_tiny_nonzero_rounding_cells(case_factory, op, sign):
    zero = case_factory(op, [E("0"), 15])
    assert check(zero, S.Float(0))["sympy_bela"]["status"] == "passed"
    assert wrong(check(zero, sign * S.Float("1e-30", 15)))
    tiny = case_factory(op, [E(f"{sign}/10**30"), 15])
    assert (
        check(tiny, S.N(sign * S.Rational(1, 10**30), 15))["sympy_bela"]["status"]
        == "passed"
    )
    assert wrong(check(tiny, S.Float(0)))


def test_numeric_zero_component_keeps_global_complex_roundoff(case_factory):
    c = case_factory("N", [E("I*pi"), 15])
    rounded = S.N(S.I * S.pi, 15) + S.Float("1e-30", 15)
    assert not wrong(check(c, rounded))
    assert wrong(check(c, S.N(S.I * S.pi, 15) + S.Float("1e-5", 15)))


def test_hermite_polynomial_domain_is_not_analytic_continuation(
    case_factory, monkeypatch
):
    from fractions import Fraction

    from just.fuzzing import _fuzz_self_check_math as math
    from just.referee._referee import Value

    m = S.Symbol("m")
    c = case_factory("simplify", [E("hermite(Symbol('m'),x)")])
    for degree in (Fraction(-3), Fraction(1, 2)):
        monkeypatch.setattr(
            math,
            "points",
            lambda *args, degree=degree, **kwargs: [{m: Value(degree), x: Value(1)}],
        )
        assert not wrong(check(c, S.S.Zero))
    monkeypatch.setattr(
        math, "points", lambda *args, **kwargs: [{m: Value(1), x: Value(1)}]
    )
    assert wrong(check(c, S.S.Zero))  # H_1(1)=2, a valid polynomial degree.


def test_integer_argument_requires_an_exact_integer_ball():
    from just.referee._referee import Uncertified, _int_arg, acb, arb, precision

    with precision(BITS):
        assert _int_arg(acb(1), "test") == 1
        # Containing ONE integer is not the same as containing ONLY integers.
        with pytest.raises(Uncertified, match="integer"):
            _int_arg(acb(arb(1, arb(2) ** -16)), "test")
