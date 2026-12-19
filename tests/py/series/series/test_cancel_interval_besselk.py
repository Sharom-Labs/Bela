"""Interval quotient reconstruction also reaches oscillatory Bessel series."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("oscillator", ["sin", "cos"])
@pytest.mark.parametrize("point", ["oo", "-oo"])
@pytest.mark.parametrize("n", [2, 4])
def test_besselk_oscillatory_argument(oscillator, point, n):
    def run(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        e = eval(f"besselk(y,(x+z)*{oscillator}(x))", ns)
        return module.srepr(module.series(e, ns["x"], eval(point, ns), n))

    assert run(sympy_bela) == run(sympy)
