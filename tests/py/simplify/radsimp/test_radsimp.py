"""radsimp, rad_rationalize, split_surds, collect_sqrt and collect_const
against SymPy."""

import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy.simplify.radsimp import _split_gcd

CASES = [
    # `coeff + rest` is Number.__add__: 0.0 + 0 is the integer 0.
    "radsimp(Float(0.0))",
    "radsimp(Float('-0.0'))",
    "radsimp(Float(2.0))",
    "radsimp(1/(2 - sqrt(2)))",
    "radsimp(1/(1 + sqrt(2)))",
    "radsimp(x/(1 + sqrt(2)))",
    "radsimp(1/(sqrt(2) + sqrt(3)))",
    "radsimp(1/(1 + sqrt(2) + sqrt(3)))",
    "radsimp(1/(1 + sqrt(2) + sqrt(3) + sqrt(5)))",
    "radsimp(1/(a + b*sqrt(c)))",
    "radsimp(1/(a + b*sqrt(c)), symbolic=False)",
    "radsimp(sqrt(2)/(2*sqrt(2) + 2))",
    "radsimp((x + y)/(sqrt(2) + sqrt(3)))",
    "radsimp(1/(2*b*sqrt(c)))",
    "radsimp(1/(1 + I))",
    "radsimp(1/(1 + 2**Rational(1,4)))",
    "radsimp(1/(sqrt(x) + sqrt(y)))",
    "radsimp(1/(sqrt(5)*(a+b) - sqrt(2)*(x+y)))",
    "radsimp(3 + 1/(1 + sqrt(2)))",
    "radsimp(sqrt(2)*x + sqrt(2))",
    "radsimp(1/(sqrt(p) + 1))",
    "radsimp(1/(1 - sqrt(3)) + 1/(1 + sqrt(3)))",
    "radsimp(Eq(x, 1/(1 + sqrt(2))))",
    "radsimp(1/(sqrt(2) + sqrt(3) + sqrt(5) + sqrt(7) + sqrt(11)))",
    "radsimp(1/(sqrt(2)+1)**2)",
    "rad_rationalize(1, 1 + sqrt(2))",
    "rad_rationalize(1, sqrt(2) + sqrt(3) + sqrt(5))",
    "split_surds(3*sqrt(3) + sqrt(5)/7 + sqrt(6) + sqrt(10) + sqrt(15))",
    "_split_gcd(55, 35, 22, 14, 77, 10)",
    "collect_sqrt(sqrt(2)*a + sqrt(2)*b)",
    "collect_sqrt(sqrt(2)*a + sqrt(2)*b + sqrt(3)*a + sqrt(3)*b)",
    "collect_sqrt(a*sqrt(3) + sqrt(2)*b + sqrt(5)*b + sqrt(2)*a)",
    "collect_sqrt(a*sqrt(2) + b, evaluate=False)",
    "collect_sqrt(a + b, evaluate=False)",
    "collect_sqrt(a*sqrt(3) + sqrt(2)*b + sqrt(5)*b + sqrt(2)*a, evaluate=False)",
    "collect_const(sqrt(3) + sqrt(3)*(1 + sqrt(2)))",
    "collect_const(sqrt(3) + sqrt(7) + s*sqrt(3) + s*sqrt(7))",
    "collect_const(sqrt(3)*sqrt(2) + sqrt(7)*sqrt(2) + 3*sqrt(3) + 3*sqrt(7))",
    "collect_const(sqrt(3)*sqrt(2) + sqrt(7)*sqrt(2) + 2*sqrt(7) + 3*sqrt(3), sqrt(3))",
    "collect_const(x - y - z)",
    "collect_const(2*x + 4*y + 2.0*z)",
    "collect_const(x/2 + y/2 + 3)",
    "simplify(x/(1 + sqrt(2)))",
    "simplify(1/(sqrt(2) + sqrt(3)))",
    "simplify((x + 1)/(sqrt(3) - 1))",
    "(1/(1+sqrt(2))).radsimp()",
    "collect_const((Rational(1,2))*sqrt(10) + (x + 1)*2)",
    "collect_const(Rational(1,2)*sqrt(10) + 2, Rational(1,2))",
    "collect_const(y*3**Rational(3,2) + Rational(1,2)*sqrt(3) + sqrt(2))",
    "radsimp(1/sqrt(2 + sqrt(3)))",
    "radsimp(1/(1 + sqrt(2 + sqrt(3))))",
    "radsimp(1/(sqrt(2)*sqrt(5) - sqrt(10) + 3))",
    "radsimp(1/(sqrt(3 + 2*sqrt(2)) - sqrt(2)))",
]


# SymPy proves the denominator rational with minimal_polynomial (through
# Expr.equals), which bela doesn't have yet.
def namespace(M):
    ns = public(M, "__")
    R = sys.modules[f"{M.__name__}.simplify.radsimp"]
    for k in ("rad_rationalize", "split_surds", "collect_sqrt", "collect_const"):
        ns[k] = getattr(R, k)
    ns["_split_gcd"] = R._split_gcd if M is sympy else _split_gcd
    ns.update({k: M.Symbol(k) for k in "xyzabcds"})
    ns["p"] = M.Symbol("p", positive=True)
    return ns


def show(M, r):
    if isinstance(r, (tuple, list)):
        return [show(M, i) for i in r]
    if isinstance(r, int):
        return r
    return M.srepr(r)


def run(M, c):
    try:
        return show(M, eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


# At these points an unguarded conjugate introduces a zero denominator.
CONJUGATE_ZEROS = {
    "radsimp(1/(a + b*sqrt(c)))": ({"a": 2, "b": 1, "c": 4}, sympy_bela.Rational(1, 4)),
    "radsimp(1/(sqrt(x) + sqrt(y)))": ({"x": 4, "y": 4}, sympy_bela.Rational(1, 4)),
    "radsimp(1/(sqrt(5)*(a+b) - sqrt(2)*(x+y)))": (
        {"a": 1, "b": 0, "x": -sympy_bela.sqrt(10) / 2, "y": 0},
        sympy_bela.sqrt(5) / 10,
    ),
    "radsimp(1/(sqrt(p) + 1))": ({"p": 1}, sympy_bela.Rational(1, 2)),
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src in CONJUGATE_ZEROS:
        ns = namespace(sympy_bela)
        values, expected = CONJUGATE_ZEROS[src]
        result = eval(src, ns)
        assert result.subs({ns[k]: v for k, v in values.items()}) == expected
    elif src == "simplify(1/(sqrt(2) + sqrt(3)))":
        # simplify also rationalizes numbers; SymPy leaves the quotient.
        m = sympy_bela
        assert eval(src, namespace(m)) == m.sqrt(3) - m.sqrt(2)
    elif src == "radsimp(1/(2*b*sqrt(c)))":
        m = sympy_bela
        ns = namespace(m)
        value = eval(src, ns)
        assert value.subs({ns["b"]: 2, ns["c"]: 0}) is m.zoo
        assert value.subs({ns["b"]: 2, ns["c"]: -4}) == -m.I / 8
    else:
        assert run(sympy_bela, src) == run(sympy, src)


_X = sympy_bela.Symbol("x")
_P = sympy_bela.Symbol("p", positive=True)
_N = sympy_bela.Symbol("n", integer=True)
_HALF_POWER_CASES = [
    (1 / (1 + _X ** sympy_bela.Rational(3, 2)), _X),
    (1 / (_X ** sympy_bela.Rational(3, 2) + sympy_bela.Rational(3, 10)), _X),
    (1 / (_X ** sympy_bela.Rational(3, 2) + sympy_bela.sqrt(_X) + 1), _X),
    (sympy_bela.sqrt(_X + 1) / sympy_bela.sqrt(_X) ** 3, _X),
    (_N ** sympy_bela.Rational(-1, 2) / (2 * _N), _N),
    (1 / (1 + _P ** sympy_bela.Rational(3, 2)), _P),
    (1 / (1 + _X ** sympy_bela.Rational(3, 4)), _X),
]


@pytest.mark.parametrize(("expr", "var"), _HALF_POWER_CASES)
def test_radsimp_keeps_the_value_of_half_integer_powers(expr, var):
    # b**(3/2) is not sqrt(b**3) for negative or complex b (they differ in
    # sign at b = -1 + 2i and b = -1); the negative real axis is the edge.
    result = sympy_bela.radsimp(expr)
    if var.is_positive:
        points = [sympy_bela.Rational(1, 4), 1, 2, 4, 9]
    elif var.is_integer:
        points = [-4, -1, 1, 3]
    else:
        points = [
            4,
            -1,
            -4,
            sympy_bela.Rational(-1, 4),
            -1 + 2 * sympy_bela.I,
            2 - 3 * sympy_bela.I,
            sympy_bela.I / 2,
        ]
    for point in points:
        want = complex(expr.subs(var, point).evalf(30))
        got = complex(result.subs(var, point).evalf(30))
        assert abs(got - want) <= 1e-12 * max(1.0, abs(want)), (point, result)


def test_radsimp_keeps_dependent_square_roots_within_the_degree_limit():
    sqrt = sympy_bela.sqrt
    denominator = 1 + sqrt(2) / 3 + sqrt(3) / 5 + sqrt(5) + sqrt(7)
    rationalized = sympy_bela.radsimp(1 / denominator)
    assert sympy_bela.fraction(rationalized)[1].is_integer
    assert sympy_bela.radsimp(1 / rationalized, max_terms=20).expand() == denominator


@pytest.mark.parametrize(
    "denominator",
    [
        "1 + 14**Rational(1, 6) + 7**Rational(1, 3) + sqrt(10)",
        "1 + sqrt(1/(2 + I))",
    ],
)
@pytest.mark.timeout(5)
def test_radsimp_bounds_large_or_nonreal_radical_denominators(denominator):
    expression = 1 / sympy_bela.sympify(denominator)
    result = sympy_bela.radsimp(expression)
    assert abs(complex((result - expression).evalf(25))) < 1e-16
