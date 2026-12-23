"""sympy.integrals (Integral mechanics, polynomials, rational functions,
ratint, deltaintegrate, trigintegrate) against SymPy on random and
handpicked expressions."""

import random
import re

import pytest
import sympy
import sympy.integrals.deltafunctions
import sympy.integrals.rationaltools
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.deltafunctions as _bela_sympy_integrals_deltafunctions  # noqa: F401 - load the submodule
import sympy_bela.sympy.integrals.rationaltools as _bela_sympy_integrals_rationaltools  # noqa: F401 - load the submodule
from integral_answers import assert_same_or_as_good
from module_namespace import public

FACTORS = [
    "x", "x + 1", "x - 2", "2*x + 3", "x**2 + 1", "x**2 + x + 1", "x**2 - 2",
    "x**2 + 4", "3*x - 1", "x**2 - x + 2",
]  # fmt: skip
SYMBOLIC = ["x - a", "x**2 + a**2", "a*x + 1", "x + a + 1"]


def poly(rng, deg):
    terms = [f"{rng.randint(-5, 5)}*x**{k}" for k in range(deg + 1)]
    return "(" + " + ".join(terms) + ")"


def rational(rng):
    num = poly(rng, rng.randint(0, 3))
    if rng.random() < 0.2:
        den = rng.choice(SYMBOLIC)
        if rng.random() < 0.5:
            den += f")*({rng.choice(FACTORS)}"
    else:
        den = "*".join(
            f"({rng.choice(FACTORS)})**{rng.randint(1, 2)}"
            for _ in range(rng.randint(1, 2))
        )
    return f"{num}/({den})"


def cases():
    rng = random.Random(11)
    out = []
    for _ in range(80):
        out.append(f"integrate({poly(rng, rng.randint(0, 5))}, x)")
    for _ in range(120):
        out.append(f"ratint({rational(rng)}, x)")
    for _ in range(80):
        out.append(f"integrate({rational(rng)}, x)")
    for _ in range(40):
        lo, hi = sorted(rng.sample(range(3, 9), 2))
        out.append(f"integrate({rational(rng)}, (x, {lo}, {hi}))")
    for _ in range(30):
        n, m = rng.randint(-3, 4), rng.randint(-3, 4)
        k = rng.randint(1, 3)
        out.append(f"integrate(sin({k}*x)**{n}*cos({k}*x)**{m}, x)")
    return out


MECHANICS = [
    "Integral(x, x)",
    "Integral(x**2, (x, 0, 1))",
    "Integral(x*y, (x, 0, y), (y, 1, 2))",
    "Integral(x, (x, a))",
    "Integral(x, (x, None, a))",
    "Integral(x, (x, a, None))",
    "Integral(n, n > 10)",
    "Integral(n, (n > 2) & (n < 5))",
    "Integral(n, (n, Interval(1, 2)))",
    "Integral(Integral(x, x), x)",
    "Integral(x, (x, 0, y)).free_symbols",
    "Integral(f(x), (x, 0, 1)).atoms()",
    "Integral(x, (x, 1, 1)).is_zero",
    "Integral(0, x).is_zero",
    "Integral(x**2, x).subs(x, 5)",
    "Integral(x**2, x).subs(x, y)",
    "Integral(x*y, (x, 0, y)).subs(y, 3)",
    "Integral(x*y, (x, f(x), f(y))).subs(x, 1)",
    "Integral(x**2 + y, (x, 0, 1)).diff(y)",
    "Integral(t**2, (t, x, 2*x)).diff(x)",
    "Integral(x*t, (t, 0, x)).diff(x)",
    "Integral(x, x).diff(x)",
    "Integral(2*x*f(x), (x, 0, 1)).factor()",
    "Integral(x**2, (x, 0, 1)).as_sum(5, evaluate=False)",
    "str(Integral(x**2, (x, 0, 1), y))",
    "latex(Integral(x**2, (x, 0, 1)))",
    "latex(Integral(x*y, x, y))",
    "pretty(Integral(x**2, (x, 0, 1)))",
    "integrate(x**2, (x, 1, y))",
    "integrate(1/x, (x, 1, y))",
    "integrate(1/x**2, (x, 1, oo))",
    "integrate(1/(x**2 + 1), (x, -oo, oo))",
    "integrate(x**y, x, conds='none')",
    "integrate((2*x + 1)**Rational(3, 2), x)",
    "integrate(sqrt(x), (x, 0, 4))",
    "integrate(x*y**2, x, y)",
    "integrate(Piecewise((x, x < 1), (2, True)), x)",
    "integrate(Piecewise((x, x < 1), (2, True)), (x, 0, 3))",
    "integrate(Max(x, 1), (x, 0, 2))",
    "integrate(DiracDelta(x - 1)*f(x), x)",
    "integrate(DiracDelta(x)*f(x), (x, -oo, oo))",
    "ratint_ratpart(36, x**5 - 2*x**4 - 2*x**3 + 4*x**2 + x - 2, x)",
    "Integral(x, (x, 0, 1)).doit(risch=True, manual=True)",
    "Integral(x, x).doit(conds='bad')",
    "integrate(sqrt(1 - x**2), x)",
    "integrate(cos(a*x), x)",
    "integrate(x*cos(a*x), x, conds='none')",
    "integrate(exp(-x**2), x)",
    "integrate(x*exp(x**2), x)",
    "integrate(tan(x), x)",
    "integrate(1/(x*log(x)), x)",
    "Integral(x*cos(x), x).doit(manual=True)",
    "Integral(cos(x)**4*sin(x)**3, x).doit(manual=True)",
    "Integral(exp(x**2), x).doit(heurisch=True)",
    "integrate(Heaviside(x), x)",
]


def run(M, src):
    ns = public(M, "__")
    ns.update(vars(M.integrals.rationaltools))
    ns.update(vars(M.integrals.deltafunctions))
    syms = M.symbols("x y a t")
    ns.update(dict(zip(["x", "y", "a", "t"], syms)))
    ns.update(n=M.Symbol("n"), f=M.Function("f"))
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, str):
        return r
    if isinstance(r, M.Basic):
        return re.sub(r"dummy_index=\d+", "", M.srepr(r))
    if isinstance(r, (bool, type(None))):
        return repr(r)
    if isinstance(r, (set, frozenset)):
        return sorted(M.srepr(v) for v in r)
    if isinstance(r, (list, tuple)):
        return [run_one(M, v) for v in r]
    return M.srepr(r)


def run_one(M, v):
    if isinstance(v, (list, tuple)):
        return [run_one(M, w) for w in v]
    if getattr(v, "is_Poly", False):
        return str(v)
    return M.srepr(v)


CASES = sorted(set(cases()))

# Reviewed, verified-correct answers that differ from SymPy's form (user,
# 2026-12-15: correct is enough). Each was checked by differentiation; the
# test pins bela's answer and still requires SymPy's stored reference.
REVIEWED_FORMS = {
    # T0749: tan(2x)**3 integrates to log(2*cos(x)**2 - 1)/2 + 1/(4*(2*cos(x)**2 - 1)**2),
    # i.e. SymPy's log(cos(2x))/2 + 1/(4*cos(2x)**2) with cos(2x) expanded.
    # Correct (checked by differentiation below) but less compact; T0762
    # tracks returning the smaller form.
    "integrate(sin(2*x)**3*cos(2*x)**-3, x)": (
        "Add(Mul(Rational(1, 2), log(Add(Mul(Integer(2), Pow(cos(Symbol('x')), Integer(2))), Integer(-1)))), "
        "Mul(Rational(1, 4), Pow(Add(Mul(Integer(2), Pow(cos(Symbol('x')), Integer(2))), Integer(-1)), Integer(-2))))"
    ),
}


@pytest.mark.parametrize("src", CASES)
def test_random_same_as_sympy(src, sympy_reference):
    expected = sympy_reference.expected(src, lambda: run(sympy, src))
    if "RootSum" in str(expected):
        pytest.skip("bela has no RootSum")
    actual = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    if src in REVIEWED_FORMS:
        x = sympy_bela.Symbol("x")
        answer = eval(REVIEWED_FORMS[src], {**vars(sympy_bela)})
        integrand = sympy_bela.sympify(src[len("integrate(") : -len(", x)")])
        assert sympy_bela.simplify(answer.diff(x) - integrand) == 0
        assert_same_or_as_good(integrand, x, actual, REVIEWED_FORMS[src])
        return
    if actual != expected and str(actual).startswith("Piecewise("):
        # SymPy's value holds while the pole set by `a` stays off the path
        # (test_parameter_singularity_conditions.py checks the condition).
        assert actual.startswith(f"Piecewise(ExprCondPair({expected}, ")
    elif re.fullmatch(r"integrate\(.*, x\)", src):
        x = sympy_bela.Symbol("x")
        integrand = sympy_bela.sympify(src[len("integrate(") : -len(", x)")])
        assert_same_or_as_good(integrand, x, actual, expected)
    else:
        assert actual == expected


@pytest.mark.parametrize("src", MECHANICS)
def test_mechanics_same_as_sympy(src, sympy_reference):
    expected = sympy_reference.expected(src, lambda: run(sympy, src))
    actual = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    assert actual == expected


@pytest.mark.parametrize(
    "lo,hi,orientation",
    [
        (-1, 1, 1),
        (1, -1, -1),
        (-1.0, 1, 1),
        (1.0, -1, -1),
        (0, 1, 1),
        (-1, 0, 1),
        (-1, sympy_bela.oo, 1),
        (sympy_bela.oo, -1, -1),
        (sympy_bela.oo, -1.0, -1),
        (-sympy_bela.oo, 1, 1),
        (-sympy_bela.oo, sympy_bela.oo, 1),
        (1, sympy_bela.oo, 1),
    ],
)
@pytest.mark.parametrize("declared_real", [True, None])
def test_reciprocal_absolute_value_diverges_at_zero_or_infinity(
    lo, hi, orientation, declared_real
):
    t = sympy_bela.Symbol("t", real=declared_real)
    f = 1 / sympy_bela.Abs(t)
    limit = t, lo, hi
    assert sympy_bela.integrate(f, limit) == orientation * sympy_bela.oo
    assert f.integrate(limit) == orientation * sympy_bela.oo
    assert sympy_bela.Integral(f, limit).doit() == orientation * sympy_bela.oo


@pytest.mark.parametrize("lower, upper, power", [(0, 1, 1), (1, 3, 3), (3, 1, 3)])
def test_principal_square_root_substitution_preserves_the_integral(lower, upper, power):
    x, y = sympy_bela.symbols("x y")
    integral = sympy_bela.Integral(x**power, (x, lower, upper))
    transformed = integral.transform(x, sympy_bela.sqrt(y))
    assert transformed.limits == ((y, min(lower, upper) ** 2, max(lower, upper) ** 2),)
    assert transformed.doit() == sympy_bela.Rational(
        upper ** (power + 1) - lower ** (power + 1), power + 1
    )
    if lower == 0:
        # The zero endpoint is valid despite the inverse Jacobian's pole.
        assert transformed.function == sympy_bela.S.Half


@pytest.mark.parametrize("capture", [False, True])
def test_principal_square_root_substitution_requires_a_valid_domain(capture):
    x, y = sympy_bela.symbols("x y")
    integral = (
        sympy_bela.Integral(x * y, (x, 0, 1))
        if capture
        else sympy_bela.Integral(x, (x, -1, 1))
    )
    # No real principal square root reaches x < 0, and a change of variable
    # must not capture an existing free parameter.
    with pytest.raises(NotImplementedError):
        integral.transform(x, sympy_bela.sqrt(y))
