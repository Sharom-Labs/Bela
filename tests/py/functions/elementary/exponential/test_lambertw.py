"""LambertW against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "LambertW(x)",
    "LambertW(x, 0, evaluate=False)",
    "LambertW(x, k)",
    "LambertW(x, -1)",
    "LambertW(0, k)",
    "LambertW(0, j)",
    "LambertW(1)",
    "LambertW(sqrt(2)).evalf(30)",
    "LambertW(2, -1).evalf()",
    "LambertW(1.2)",
    "LambertW(1.2, -1).n()",
    "LambertW(-1.0)",
    "LambertW(-0.2, -1).evalf(20)",
    "LambertW(1 + I).evalf()",
    "LambertW(3, 2).evalf()",
    "LambertW(x).is_finite",
    "LambertW(-1).is_comparable",
    "LambertW(x).series(x, 0, 5)",
    "LambertW(x**2 + x).series(x, 0, 4)",
    "LambertW(1 + x).series(x, 0, 1)",
    "LambertW(x).as_leading_term(x)",
    "LambertW(2 + x).as_leading_term(x)",
    "LambertW(x).subs(x, E)",
    "LambertW(x).func",
    "LambertW(x, k).args",
    "str(LambertW(x, k))",
    "latex(LambertW(x))",
    "latex(LambertW(x, k))",
    "latex(LambertW(x)**2)",
    "pretty(LambertW(x, k))",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        k=M.Symbol("k"),
        j=M.Symbol("j", integer=True, nonzero=True),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n", negative=True),
        na=M.Symbol("na", nonzero=True, algebraic=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    if isinstance(v, (bool, type(None), str, type)):
        return repr(v) if not isinstance(v, type) else v.__name__
    return M.srepr(v) + " | " + str(v)


# Cases where SymPy 1.14 is wrong (docs/known-differences, docs/known-differences.md):
# the corrected bela answer, written as an expression evaluated the same way.
KNOWN_SYMPY_BUGS = {
    # docs/known-differences/lambertw-series-about-a-nonzero-argument-uses-the-zero-expansion.md
    "LambertW(1 + x).series(x, 0, 1)": "LambertW(1) + O(x)",
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src in KNOWN_SYMPY_BUGS:
        assert run(sympy_bela, src) == run(sympy_bela, KNOWN_SYMPY_BUGS[src])
        assert run(sympy, src) != run(sympy, KNOWN_SYMPY_BUGS[src])
        return
    assert run(sympy_bela, src) == run(sympy, src)
