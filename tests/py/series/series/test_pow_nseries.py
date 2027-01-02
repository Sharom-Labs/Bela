"""Pow._eval_nseries against SymPy: each term is ``terms[e1]*inco*x**ex``
built left to right, so a number times a sum distributes (``3*(y + 1)``
is ``3*y + 3``) before the power of x joins."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "((x + y + 1)**2).nseries(x, 0, 3)",
    "((x + y + 1)**3).nseries(x, 0, 4)",
    "((o + x + 1)**2).nseries(x, 0, 3)",
    "((x + 2)**2).nseries(x, 0, 3)",
    "((x + y)**2).nseries(x, 0, 3)",
    "((x + 2*y)**3).nseries(x, 0, 4)",
    "((x + y + 1)**-1).nseries(x, 0, 3)",
    "((sin(x) + y + 1)**2).nseries(x, 0, 3)",
    "((x + y + 1)**2).series(x, 0, 3)",
]


def run(M, src):
    ns = dict(vars(M))
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), o=M.Symbol("o", odd=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("power,offset", [(2, 3), (4, 2)])
def test_even_root_expands_on_its_local_positive_branch(power, offset):
    s = sympy_bela
    x = s.Symbol("x")
    u = s.sin(x) - offset
    root = (u**power) ** s.Rational(1, power)
    # u is negative near zero. The real principal root is -u there.
    assert root.nseries(x, 0, 4).removeO().expand() == offset - x + x**3 / 6
    assert s.limit((root - offset) / x, x, 0) == -1
    assert s.limit(((x**power) ** s.Rational(1, power) - 1), x, -1) == 0


@pytest.mark.parametrize("case", ["quadratic", "sine", "square_root"])
def test_complex_power_series_respects_its_real_magnitude_order(case):
    from mpmath import mp

    s = sympy_bela
    x = s.Symbol("x")
    if case == "quadratic":
        base, power, n = x + x**2, 3 * s.I, 2
    elif case == "sine":
        base, power, n = s.sin(x), s.I, 3
    else:
        base, power, n = s.sqrt(1 + x) - 1, s.I, 2
    series = (base**power).series(x, 0, n)
    assert series.getO() == s.Order(x**n, x)
    with mp.workdps(40):
        for denominator in (1000, 10000):
            t = mp.mpf(1) / denominator
            if case == "quadratic":
                expected = (t + t**2) ** (3 * mp.j)
            elif case == "sine":
                expected = mp.sin(t) ** mp.j
            else:
                expected = (mp.sqrt(1 + t) - 1) ** mp.j
            value = complex(
                series.removeO().subs(x, s.Rational(1, denominator)).evalf(30)
            )
            assert abs(value - expected) < 10 * t**n


@pytest.mark.parametrize(
    "text, n",
    [
        ("x**I*(1 + x)", 2),
        ("x**I/(1 + x)", 2),
        ("x**I*exp(x)", 3),
        ("x**(1 + I)*exp(x)", 3),
        ("x**(2*I)*cos(x)", 4),
        ("x**(1/2 + I)*sin(x)", 3),
        ("x**(-1 - 2*I)*log(1 + x)", 2),
    ],
)
def test_a_factor_with_a_complex_exponent_keeps_every_term(text, n):
    s = sympy_bela
    x = s.Symbol("x")
    f = s.sympify(text, rational=True)
    series = f.series(x, 0, n)
    assert series.getO() == s.Order(x**n, x)
    for denominator in (100, 1000):
        at = s.Rational(1, denominator)
        difference = (series.removeO() - f).subs(x, at).evalf(30)
        assert abs(complex(difference)) < 10 * float(at) ** n
