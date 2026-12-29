"""An isolating interval names the domain of its polynomial's coefficients."""

import sympy_bela.sympy as sp
from sympy_bela.sympy import QQ, ZZ

x = sp.Symbol("x")


def test_domain():
    real, upper, lower = (sp.CRootOf(x**3 - x - 1, i)._get_interval() for i in range(3))
    assert real.dom is ZZ
    assert upper.dom is QQ
    assert lower.dom is QQ
    assert real.refine().dom is ZZ
    assert upper.refine().dom is QQ
