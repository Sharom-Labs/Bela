"""The Arb referee (just/_referee*.py): certified-right, certified-wrong and
uncertified paths of the evaluator, the judgements and the verdicts."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


from fractions import Fraction

import pytest
import sympy as S

pytest.importorskip("flint")

from just.referee._referee import Uncertified, Value, compare, enclose, parse, points
from just.referee._referee_judge import (
    Side,
    check_antiderivative,
    check_assumptions,
    check_definite,
    check_derivative,
    check_limit,
    check_matrix,
    check_nsolve,
    check_numeric,
    check_roots,
    check_solutions,
    check_sum,
    check_value,
    combine,
    judge,
)

x = S.Symbol("x")
r = S.Symbol("r", real=True)
X = ["sym", "x"]


def ok(e):
    return ["ok", S.srepr(e)]


# -- evaluation ---------------------------------------------------------------


def test_enclosure_is_certified_and_tight():
    v = enclose(S.pi * S.E, {})
    assert v.rel_accuracy_bits() >= 100
    assert abs(float(v.real.mid()) - float(S.N(S.pi * S.E, 30))) < 1e-14


@pytest.mark.parametrize(
    "expr",
    [S.oo + x, S.zoo, S.nan, S.Function("f")(x), 1 / (x - x.subs(x, S.Rational(1, 3)))],
)
def test_unsupported_or_singular_is_uncertified(expr):
    p = {x: Value(Fraction(1, 3))}
    with pytest.raises(Uncertified):
        enclose(expr, p)


def test_piecewise_condition_must_be_decided():
    pw = S.Piecewise((r, r > 0), (-r, True))
    assert compare(pw, S.Abs(r), {r: Value(Fraction(-2, 3))}) == "equal"
    with pytest.raises(Uncertified):  # a ball across the branch boundary
        compare(pw, S.Abs(r), {r: Value(Fraction(0), rad=Fraction(1, 10**6))})


def test_principal_branches_match_sympy():
    p = {x: Value(Fraction(-5, 3))}
    for e in [S.sqrt(x), x ** S.Rational(1, 3), S.log(x), S.acot(x), S.atanh(x - 3)]:
        v = enclose(e, p)
        ref = complex(S.N(e.subs(x, S.Rational(-5, 3)), 30))
        assert abs(complex(v.real.mid()) + 1j * float(v.imag.mid()) - ref) < 1e-12


def test_parse_reads_fuzzer_renderings():
    v = parse(
        "[Integer(1), set{Symbol('x'), Rational(1, 2)}, {Integer(1): Integer(2)}]"
    )
    assert v[0] == 1 and set(v[1]) == {x, S.Rational(1, 2)} and v[2] == {1: 2}


def test_points_respect_assumptions():
    k, p, n = (
        S.Symbol("k", integer=True),
        S.Symbol("p", positive=True),
        S.Symbol("n", negative=True),
    )
    for pt in points({k, p, n, x}, 6, seed=3):
        assert pt[k].re.denominator == 1 and pt[k].im == 0
        assert pt[p].re > 0 and pt[n].re < 0


# -- judgements: right / wrong / unknown --------------------------------------


def test_value_equivalent_forms_and_wrong_simplification():
    assert check_value((x + 1) ** 2, x**2 + 2 * x + 1).status == "right"
    wrong = check_value(x, S.sqrt(x**2))
    assert wrong.status == "wrong" and wrong.witness
    assert check_value(S.Function("f")(x), x).status == "unknown"


def test_float_tolerance():
    assert check_value(S.Float("0.1") * x, x / 10).status == "right"
    # a difference beyond the tolerance may be roundoff: never "wrong"
    assert check_value(S.Float("0.1") * x, x / 9).status == "unknown"


def test_antiderivative_and_derivative():
    assert check_antiderivative(-S.cos(x), S.sin(x), x).status == "right"
    assert check_antiderivative(S.cos(x), S.sin(x), x).status == "wrong"
    assert check_derivative(S.sin(x), S.cos(x), x).status == "right"
    assert check_derivative(S.sin(x), -S.cos(x), x).status == "wrong"
    # log(x) crosses its branch cut: the cut-free disc check refuses, not fails
    assert check_derivative(S.log(x), 1 / x, x).status in ("right", "unknown")


def test_solutions_and_roots():
    assert check_solutions(x**2 - 2, x, [S.sqrt(2), -S.sqrt(2)]).status == "right"
    assert check_solutions(x**2 - 2, x, [S.sqrt(3)]).status == "wrong"
    assert (
        check_roots((x - 1) ** 2 * (x + 2), x, {S.S.One: 2, S.Integer(-2): 1}).status
        == "right"
    )
    assert (
        check_roots((x - 1) * (x + 2), x, {S.S.One: 2, S.Integer(-2): 1}).status
        == "wrong"
    )


def test_numeric_values():
    assert check_numeric(S.pi, S.N(S.pi, 30), 30).status == "right"
    assert check_numeric(S.pi, S.Float("3.1416", 15), 15).status == "wrong"
    assert check_numeric(x, S.Float(1), 15).status == "unknown"


def test_nsolve_interval_newton():
    assert (
        check_nsolve(x**2 - 2, x, S.Float("1.41421356237310", 15), 15).status == "right"
    )
    assert check_nsolve(x**2 - 2, x, S.Float("1.5", 15), 15).status == "wrong"


def test_limit_enclosure():
    assert check_limit(S.cos(x), x, S.Integer(0), "+", S.Integer(1)).status == "right"
    assert check_limit(S.cos(x), x, S.Integer(0), "+", S.Integer(0)).status == "wrong"
    # removable singularity: Arb can't enclose sin(x)/x on a ball around 0
    assert (
        check_limit(S.sin(x) / x, x, S.Integer(0), "+", S.Integer(1)).status
        == "unknown"
    )


def test_definite_integral_and_sum():
    assert (
        check_definite(S.exp(-(x**2)), x, 0, 1, S.sqrt(S.pi) * S.erf(1) / 2).status
        == "right"
    )
    assert check_definite(S.exp(-(x**2)), x, 0, 1, S.erf(1)).status == "wrong"
    k = S.Symbol("k", integer=True)
    assert check_sum(1 / k**2, k, 1, 50, S.harmonic(50, 2)).status == "right"
    assert check_sum(1 / k**2, k, 1, 50, S.pi**2 / 6).status == "wrong"


def test_matrix_checks():
    M = S.Matrix([[x, 1], [2, x]])
    assert check_matrix("det", M, x**2 - 2).status == "right"
    assert check_matrix("det", M, x**2 + 2).status == "wrong"
    A = S.Matrix([[1, 1], [2, 1]])
    assert (
        check_matrix("eigenvals", A, {1 + S.sqrt(2): 1, 1 - S.sqrt(2): 1}).status
        == "right"
    )
    assert (
        check_matrix("eigenvals", A, {1 + S.sqrt(3): 1, 1 - S.sqrt(2): 1}).status
        == "wrong"
    )


def test_assumption_counterexample():
    from just.fuzzing._fuzz_ops import ASSUMPTIONS

    claims = [None] * len(ASSUMPTIONS)
    claims[ASSUMPTIONS.index("is_positive")] = True
    assert check_assumptions(r - 5, claims).status == "wrong"
    assert check_assumptions(r**2 + 1, claims).status == "unknown"  # no counterexample


# -- verdicts -----------------------------------------------------------------


def test_combine():
    R, W, U, A = (Side(s) for s in ("right", "wrong", "unknown", "absent"))
    assert combine(R, R) == "equivalent"
    assert combine(W, R) == "bela-right"
    assert combine(A, R) == "bela-right"
    assert combine(R, W) == "sympy-right"
    assert combine(W, W) == "both-wrong"
    assert combine(U, W) == "bela-wrong"
    assert combine(W, U) == "sympy-wrong"
    assert combine(U, R) == "uncertified"


def test_judge_fuzz_cases():
    simp = {"kind": "expr", "op": "simplify", "arg": None,
            "desc": ["fn", "sqrt", ["pow", X, ["int", 2]]]}  # fmt: skip
    assert judge(simp, ok(S.sqrt(x**2)), ok(x))["verdict"] == "sympy-right"
    integ = {"kind": "expr", "op": "integrate", "arg": None, "desc": ["fn", "sin", X]}
    assert judge(integ, ok(S.cos(x)), ok(-S.cos(x)))["verdict"] == "bela-right"
    assert judge(integ, ok(S.cos(x)), ok(S.cos(x)))["verdict"] == "both-wrong"
    exp = {"kind": "expr", "op": "expand", "arg": None,
           "desc": ["pow", ["add", X, ["int", 1]], ["int", 2]]}  # fmt: skip
    assert judge(exp, ok(x**2 + 2 * x + 1), ok((x + 1) ** 2))["verdict"] == "equivalent"
    latex = {"kind": "expr", "op": "latex", "arg": None, "desc": X}
    assert judge(latex, ["ok", "'x'"], ["ok", "'y'"])["verdict"] == "uncertified"
    assert judge(integ, ["err", "NotImplementedError"], ok(-S.cos(x)))["verdict"] == (
        "bela-right"
    )


@pytest.mark.parametrize(
    "a",
    [
        S.S.Half,
        S.Rational(3, 2),
        S.Integer(2),
        -S.S.Half,
        S.Rational(1, 3),
        S.Rational(-8, 3),
        S.Rational(14, 3),
        S.Rational(1, 3) + S.I / 7,
    ],
)
def test_appell_euler_integral_matches_independent_2f1_reduction(a):
    # Distinct complex arguments outside the bidisk; partial fractions give
    # an independent 2F1 identity without Appell evaluation or quadrature.
    z, w = 2 + S.I, -3 + S.I / 2
    f = S.appellf1(a, 1, 1, a + 1, z, w, evaluate=False)
    expected = (z * S.hyper([a, 1], [a + 1], z) - w * S.hyper([a, 1], [a + 1], w)) / (
        z - w
    )
    assert compare(f, expected, {}) == "equal"
    assert enclose(f, {}).rel_accuracy_bits() >= 100


@pytest.mark.parametrize(
    "args",
    [
        (S.S.Half, 1, 1, 2, -1, -2),  # c-a != 1
        (-1, 1, 1, 0, -1, -2),  # parameter pole
        (65, 1, 1, 66, -1, -2),  # degree budget
        (S.Rational(1, 3), 65, 1, S.Rational(4, 3), -1, -2),
        (S.S.Half, 1, 1, S.Rational(3, 2), 2, -2),  # parameter cut
    ],
)
def test_appell_euler_integral_declines_unproved_domains(args):
    with pytest.raises(Uncertified):
        enclose(S.appellf1(*args, evaluate=False), {})


def test_appell_disk_with_complex_parameter_ball_matches_independent_2f1():
    a = S.Symbol("a")
    z = S.Rational(1, 32) + S.I / 64
    f = S.appellf1(a, S.Rational(2, 3), S.Rational(-4, 3), a + 1, z, z, evaluate=False)
    expected = S.hyper([a, S.Rational(-2, 3)], [a + 1], z)
    point = {a: Value(Fraction(-8, 3), Fraction(1, 7), Fraction(1, 2**180), real=False)}
    assert compare(f, expected, point) == "equal"
    assert enclose(f, point).rel_accuracy_bits() >= 100


@pytest.mark.parametrize("index", range(3))
def test_appell_continuation_retains_actual_stress_candidates(index):
    # Actual formerly unknown candidates, not the suite's recorded answers.
    row = (
        (
            Path(__file__).resolve().parents[4]
            / "tests/py/tooling/data/rubi-stress-appell.tsv"
        )
        .read_text()
        .splitlines()[index]
    )
    integrand, primitive = (S.sympify(v) for v in row.split("\t"))
    assert check_antiderivative(primitive, integrand, x).status == "right"
    assert check_antiderivative(2 * primitive, integrand, x).status == "wrong"


def test_appell_euler_antiderivative_accepts_right_rejects_wrong():
    f = 1 / (S.sqrt(1 + x * x) * S.sqrt(1 + 2 * x * x))
    primitive = x * S.appellf1(
        S.S.Half, S.S.Half, S.S.Half, S.Rational(3, 2), -x * x, -2 * x * x
    )
    assert check_antiderivative(primitive, f, x).status == "right"
    assert check_antiderivative(2 * primitive, f, x).status == "wrong"
