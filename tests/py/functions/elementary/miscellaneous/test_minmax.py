"""Min and Max against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Max(x, y)",
    "Max(y, x)",
    "Min(x, y)",
    "Max(1, 2)",
    "Max(1, 2, 3)",
    "Min(3, -1, 2)",
    "Max(x, x)",
    "Max(x, oo)",
    "Max(x, -oo)",
    "Min(x, oo)",
    "Min(x, -oo)",
    "Max(x, Max(y, z))",
    "Max(x, Min(y, z))",
    "Min(x, Max(x, y))",
    "Max(x, Min(x, y))",
    "Max(1, x, 2)",
    "Max(x, 1, Max(2, y))",
    "Min(x, 1, Min(2, y))",
    "Max(p, 0)",
    "Max(p, -1)",
    "Max(n, 0)",
    "Max(p, n)",
    "Min(p, n)",
    "Max(x, x + 1)",
    "Max(x + 1, x)",
    "Min(x, x - 1)",
    "Max(x, 2*x)",
    "Max(p, 2*p)",
    "Min(p, 2*p)",
    "Max(pi, E)",
    "Min(pi, E, 3)",
    "Max(sqrt(2), Rational(3, 2))",
    "Max(1.5, 2)",
    "Max(1.5, x)",
    "Min(Rational(1, 3), Rational(1, 2))",
    "Max(Max(x, 1), Max(y, 1))",
    "Min(Max(x, 1), Max(x, 2))",
    "Max(Min(x, 1), Min(x, 2))",
    "Max(Min(x, y), Min(x, z))",
    "Min(Max(x, y), Max(x, z))",
    "Max(Min(1, x), 2)",
    "Min(Max(3, x), 2)",
    "Max(Min(3, x), 2)",
    "Min(Max(1, x), 2)",
    "Max(x, y).diff(x)",
    "Max(x, y, z).diff(x)",
    "Min(x, y).diff(y)",
    "Max(x**2, y).diff(x)",
    "Max(x, 2*x).diff(x)",
    "Max(x, y).subs(x, 3)",
    "Max(x, y).subs({x: 1, y: 2})",
    "Max(x, y).is_real",
    "Max(r, s).is_real",
    "Max(p, x).is_positive",
    "Min(p, x).is_positive",
    "Max(n, x).is_negative",
    "Min(n, x).is_negative",
    "Max(p, q).is_positive",
    "Min(i, j).is_integer",
    "Max(i, x).is_integer",
    "Max(p, q).is_nonnegative",
    "Max(x, y).args",
    "Max(x, y).func",
    "Min(x, y, 1).args",
    "Max(x, y) + Max(y, x)",
    "Max(x, y)*2",
    "Max(I, x)",
    "Max(1 + I, 2)",
    "Min(x, nan)",
    "Max(x, y).evalf()",
    "Max(pi, x).evalf()",
    "Max(pi, x).n(5)",
    "Max(x, y).free_symbols",
    "Max(x, y).has(x)",
    "Max(r, s).is_extended_real",
    "Max(x, y) == Max(y, x)",
    "Max(x, y, evaluate=False)",
    "Max(1, 2, evaluate=False)",
    "Max(x, x, evaluate=False)",
    "Max(x, evaluate=False)",
    "str(Max(x, y, z))",
    "Max(r, -r)",
    "Max(r, r + 1)",
    "Max(r, r - 1, r + 2)",
    "Min(r, 1 - r)",
    "Max(x - 1, x + 1, y)",
    "Max(p, 1/p)",
    "Max(sin(x), cos(x))",
    "Max(Abs(x), 0)",
    "Max(Abs(x), -1)",
    "Min(Abs(x), -1)",
    "Max(x**2, 0)",
    "Max(r**2, 0)",
    "Min(r**2, -1)",
    "Max(3, 4, 5, x, 2)",
    # x >= AccumBounds raises TypeError for a non-real x: not connected.
    "Max(x, AccumBounds(-1, 1))",
    "Min(x, y, AccumBounds(-1, 1))",
    "Max(p, AccumBounds(-1, 1))",
    "Max(x, sin(-oo)).subs(y, 0)",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        n=M.Symbol("n", negative=True),
        r=M.Symbol("r", real=True),
        s=M.Symbol("s", real=True),
        i=M.Symbol("i", integer=True),
        j=M.Symbol("j", integer=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (set, frozenset)):
        return repr(sorted(str(a) for a in v))
    if isinstance(v, (bool, type(None), str, type)):
        return repr(v) if not isinstance(v, type) else v.__name__
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src in {"Max(p, x).is_positive", "Min(n, x).is_negative"}:
        # Substituting an infinity into the unrestricted argument can make
        # the result infinite, while substituting zero gives a finite extremum.
        assert run(sympy_bela, src) == "None"
    else:
        assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("name, sign", [("Max", 1), ("Min", -1)])
def test_extrema_of_unrestricted_arguments_are_not_known_finite(name, sign):
    x = sympy_bela.Symbol("x")
    op = getattr(sympy_bela, name)
    expr = op(2 * sign, x)
    assert expr.is_finite is None
    assert expr.is_real is None
    assert expr.subs(x, sign * sympy_bela.oo).is_finite is False
    assert expr.subs(x, 0).is_finite is True
    r = sympy_bela.Symbol("r", real=True)
    assert op(2 * sign, r).is_finite is True


def test_extrema_keep_their_extended_sign_for_unrestricted_arguments():
    s = sympy_bela
    x = s.Symbol("x")
    largest, smallest = s.Max(0, x), s.Min(-1, x)
    assert largest.is_extended_nonnegative is True
    assert smallest.is_extended_negative is True
    assert s.sqrt(largest**2) == s.Abs(largest) == largest
    assert s.Abs(smallest) == -smallest
    assert (s.Max(1, x) > 0) == s.true
