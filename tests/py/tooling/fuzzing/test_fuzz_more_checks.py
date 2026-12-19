"""Independent oracles must reject bad candidates without calling producers."""

import sys
from pathlib import Path

import pytest
import sympy_bela.sympy as m

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_checked_grammar import case
from just.fuzzing._fuzz_result_check import check, verdicts
from just.fuzzing._fuzz_run import Driver

EXACT = "proven-by-exact-check"
REFUTED = "refuted"
UNKNOWN = "unknown"
x = m.Symbol("x")


def verdict(op, args, result, **kwargs):
    return verdicts(m, op, args, kwargs, result)[0]["kind"]


def test_symbolic_root_fallback_guards_the_original_domain():
    a = m.Symbol("a", negative=True)
    eq = m.Abs(a) * (x - 2)
    assert verdict("solve", [eq, x], [m.Integer(2)]) == EXACT
    assert verdict("solve", [eq, x], [m.Integer(3)]) == REFUTED
    pole = m.Mul(x - 2, m.Pow(x - 2, -1, evaluate=False), evaluate=False)
    assert verdict("solve", [pole, x], [m.Integer(2)]) != EXACT


def test_complex_spelling_of_real_antiderivative():
    a = m.Symbol("a", positive=True)
    inp = a * m.exp(x**2)
    primitive = -m.I * m.sqrt(m.pi) * a * m.erf(m.I * x) / 2
    assert verdict("integrate", [inp, x], primitive) == UNKNOWN
    assert verdict("integrate", [inp, x], 2 * primitive) == REFUTED


def test_ode_held_continuous_primitive_and_wrong_sign():
    f = m.Function("f")(x)
    e = f.diff(x) - m.exp(x**2)
    held = m.Integral(m.exp(x**2), x)
    c = m.Symbol("C1")
    assert verdict("dsolve", [e, f], m.Eq(f, held)) == UNKNOWN
    assert verdict("dsolve", [f.diff(x) - x, f], m.Eq(f, c + m.Integral(x, x))) == EXACT
    assert verdict("dsolve", [e, f], m.Eq(f, c + held)) == EXACT
    assert verdict("dsolve", [e, f], m.Eq(f, -held)) == REFUTED
    assert verdict("dsolve", [e, f], m.Eq(f, m.Integral(1 / x, x))) == UNKNOWN
    assert verdict("dsolve", [e, f], m.Eq(f, held**2)) == UNKNOWN
    assert verdict("dsolve", [e, f], m.Eq(f, held), ics={f.subs(x, 0): 0}) == UNKNOWN


def test_inverse_exception_must_be_supported_by_a_singular_matrix():
    from sympy_bela.sympy.matrices.exceptions import NonInvertibleMatrixError

    error = NonInvertibleMatrixError("singular")
    assert (
        check(m, [("python-error", "MatrixBase.inv", [m.Matrix([[0]])], {}, error)])[
            "kind"
        ]
        == EXACT
    )
    assert (
        check(m, [("python-error", "MatrixBase.inv", [m.Matrix([[1]])], {}, error)])[
            "kind"
        ]
        == REFUTED
    )
    assert (
        check(
            m, [("python-error", "MatrixBase.inv", [m.Matrix([[0]])], {}, ValueError())]
        )["kind"]
        == UNKNOWN
    )
    driver = Driver(5)
    try:
        row = case(101, 0, ["MatrixBase.inv"])
        row["desc"][3] = [["$s", "E", "Matrix([[1,1],[1,1]])"]]
        report = driver.run(0, row, sides=("sympy_bela",))
        assert report["sympy_bela"][0] == "err"
        assert report["result_check"]["kind"] == EXACT
    finally:
        driver.close()


@pytest.mark.parametrize("domain, expected", [("ZZ", 2 * x - 2), ("QQ", x - 1)])
def test_gcd_checks_content_and_maximality(domain, expected):
    p = lambda e: m.Poly(e, x, domain=domain)
    args = [p(-4 * (x - 1) ** 2), p(6 * (x - 1) * (x + 1))]
    assert verdict("Poly.gcd", args, p(expected)) == EXACT
    assert verdict("Poly.gcd", args, p(1)) == REFUTED


def test_resultant_checks_orientation_and_zero():
    args = [m.Poly(x - 2, x), m.Poly(x - 3, x)]
    assert verdict("Poly.resultant", args, m.Integer(-1)) == EXACT
    assert verdict("Poly.resultant", args, m.Integer(1)) == REFUTED
    assert verdict("Poly.resultant", [args[0], args[0]], m.S.Zero) == EXACT


@pytest.mark.parametrize(
    ("value", "result", "decimal"),
    [
        (m.Float("0.1"), m.Rational(1, 10), EXACT),
        # A rational approximation is not refuted by exact inequality with
        # the printed decimal; binary-exact conversion still is.
        (m.Float("2.00000000000000000001", 80), m.Integer(2), UNKNOWN),
    ],
    ids=["decimal", "near_integer"],
)
def test_nsimplify_distinguishes_decimal_from_binary_exact_conversion(
    value, result, decimal
):
    assert verdict("nsimplify", [value], result, rational=True) == decimal
    assert (
        verdict(
            "nsimplify",
            [value],
            result,
            rational=True,
            rational_conversion="exact",
        )
        == REFUTED
    )
    if decimal == EXACT:
        assert verdict("nsimplify", [value], result) == UNKNOWN


def test_branch_aware_log_and_power_checks():
    u, v = m.symbols("u v", positive=True)
    for op, args, got in [
        ("powsimp", [m.sqrt(u) * m.sqrt(v)], m.sqrt(u * v)),
        ("logcombine", [m.log(u) + m.log(v)], m.log(u * v)),
        ("expand_log", [m.log(u / v)], m.log(u) - m.log(v)),
    ]:
        assert verdict(op, args, got) == EXACT
        assert verdict(op, args, got + 1) == REFUTED
        assert verdict(op, args, got, force=True) == UNKNOWN
    x, y = m.symbols("x y", negative=True)
    assert verdict("logcombine", [m.log(x) + m.log(y)], m.log(x * y)) == UNKNOWN
    assert verdict("powsimp", [m.sqrt(x) * m.sqrt(y)], m.sqrt(x * y)) == UNKNOWN


def test_ball_separation_refutes_near_identity_without_rounding_to_zero():
    from just.fuzzing._fuzz_recovery import real_points

    a = m.log(m.Integer(2), evaluate=False)
    b = m.Add(a, m.Rational(1, 2**400), evaluate=False)
    row = real_points(m, a, b, "near-identity")
    assert row["kind"] == REFUTED


def test_definite_integral_orientation_and_poles():
    assert verdict("integrate", [x**2, (x, 2, -1)], m.Integer(-3)) == EXACT
    assert verdict("integrate", [x**2, (x, 2, -1)], m.Integer(3)) == REFUTED
    assert verdict("integrate", [1 / x, (x, -1, 1)], m.S.Zero) == UNKNOWN
