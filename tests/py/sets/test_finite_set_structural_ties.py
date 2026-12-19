"""FiniteSet's numeric sort-key ties keep the set table's order, and every
element's hash shapes that table: number symbols, infinities and compound
expressions too, not only atoms (fuzz: `FiniteSet(pi, -0.0, -0.0)`)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "other", ["pi", "E", "I", "oo", "zoo", "sin(x)", "x + 1", "2*x", "Interval(0, 1)"]
)
@pytest.mark.parametrize("value", ["-0.0", "-2.5", "0.125", "1e1000"])
@pytest.mark.parametrize(
    "source",
    [
        "FiniteSet(o, hi, lo)",
        "FiniteSet(lo, hi, o, 1)",
        "Union(FiniteSet(o, hi, lo), FiniteSet(Rational(1, 2), x))",
        "Complement(S.Complexes, Union(FiniteSet(o, hi, lo), FiniteSet(Rational(1, 2), x)))",
    ],
)
def test_finite_set_structural_ties(other, value, source):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns.update(
            o=eval(other, ns), hi=module.Float(value, 60), lo=module.Float(value, 30)
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (other, value, source)
