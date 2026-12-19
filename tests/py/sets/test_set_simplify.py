"""``simplify`` of sets (and ``Set.simplify``) against SymPy: only the
Expr nodes that are not sums, products or powers have their arguments
simplified (a ``Lambda`` included), then the set is done (an ``ImageSet``
evaluates); ``FiniteSet`` simplifies its elements."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Interval(0, 1)",
    "Union(Interval(0, 1), Interval(2, 3))",
    "FiniteSet(t, 2)",
    "Interval(t, 3)",
    "Interval(sin(2*x**2 + 2*x), 3)",
    "Complement(S.Reals, FiniteSet(t))",
    "ConditionSet(x, Eq(t, x), S.Reals)",
    "ImageSet(Lambda(x, t + x), S.Integers)",
    "ImageSet(Lambda(x, sin(2*x**2 + 2*x)), S.Integers)",
    "Union(Interval(0, 1), FiniteSet(t))",
    "ProductSet(FiniteSet(t), Interval(0, 1))",
    "Interval(-Abs(-x), 5)",
    "Lambda(x, t)",
    "continuous_domain(tan(x), x, Interval(-5, 5))",
    "continuous_domain(1/(x**2 - 1), x, S.Reals)",
    "Union(ImageSet(Lambda(x, x + 1), S.Integers), Interval(0, 1)).doit()",
]


def run(M, src, method):
    ns = public(M)
    ns["continuous_domain"] = import_module(
        f"{M.__name__}.calculus.util"
    ).continuous_domain
    x = M.Symbol("x")
    ns["x"] = x
    ns["t"] = M.sin(x) ** 2 + M.cos(x) ** 2
    try:
        s = eval(src, ns)
        return str(s.simplify() if method else M.simplify(s))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("method", [False, True])
@pytest.mark.parametrize("src", CASES)
def test_simplify_as_sympy(src, method, sympy_reference):
    want = sympy_reference.expected_value(
        ("set-simplify", src, method), lambda: run(sympy, src, method)
    )
    assert run(sympy_bela, src, method) == want
