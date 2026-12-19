"""Truncated powers ``(b - x)**(a - 1)*Heaviside(b - x)`` with ``a - 1 = 1``
(a factor that is not a power), the antiderivative ``Piecewise`` of
``hyperexpand(G, place=0)`` for disconnected contour domains, and
``find_substitutions``' ``has_free`` test on derivative variables: against
SymPy. ``integrate((1 - x)*Heaviside(1 - x), (x, 0, 1))`` was 0."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public

CASES = [
    "integrate((1 - x)*Heaviside(1 - x), x)",
    "integrate((1 - x)*Heaviside(1 - x), (x, 0, 1))",
    "integrate((1 - x)*Heaviside(1 - x), (x, 0, 3))",
    "integrate(Heaviside(1 - x), x)",
    "integrate(Heaviside(1 - x), (x, 0, 1))",
    "integrate((2 - x)*Heaviside(2 - x), x)",
    "integrate((2 - x)*Heaviside(2 - x), (x, 0, 1))",
    "integrate((x - 1)*Heaviside(x - 1), (x, 0, 1))",
    "integrate((1 - x)**2*Heaviside(1 - x), x)",
    "integrate((1 - x)**2*Heaviside(1 - x), (x, 0, 1))",
    "integrate(x*Heaviside(1 - x), (x, 0, 1))",
    (
        "integrate(integrate(integrate(DiracDelta(x - y - z), (z, 0, oo)),"
        " (y, 0, 1), meijerg=False), (x, 0, 1))"
    ),
    "find_substitutions(Derivative(f(x), x)*Derivative(f(x), (x, 2)), x, u)",
]


def run(M, src):
    from importlib import import_module

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        u=M.Symbol("u"),
        f=M.Function("f"),
        find_substitutions=import_module(
            M.__name__ + ".integrals.manualintegrate"
        ).find_substitutions,
    )
    try:
        v = eval(src, ns)
        if isinstance(v, list):
            return repr([tuple(map(str, t)) for t in v])
        return M.srepr(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_meijer_truncated_powers(src):
    expected, actual = run(sympy, src), run(sympy_bela, src)
    # docs/known-differences/definite-integrals-jump-between-the-ends.md: SymPy's
    # Piecewise is wrong for x < -1 (or x < -2).
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_truncated_powers", src), expected, actual
    )
    assert actual == expected
