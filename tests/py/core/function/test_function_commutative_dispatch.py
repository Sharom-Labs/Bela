"""Function commutativity is a handler, not an eagerly learned class fact."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "source",
    [
        "polygamma(Rational(101,103),-oo).is_finite",
        "polygamma(Rational(107,109),-oo).is_extended_real",
        "polygamma(Rational(113,127),-oo).is_extended_positive",
        "sin(x).is_commutative",
        "sin(A).is_commutative",
        "cos(x).is_commutative",
        "gamma(A).is_commutative",
        "Min(x,y).is_commutative",
        "Max(x,y).is_commutative",
        "Piecewise((x,Eq(x,0)),(A,True)).is_commutative",
    ],
)
def test_function_commutativity_dispatch(source):
    def run(module):
        import_module(module.__name__ + ".core.cache").clear_cache()
        ns = vars(module).copy()
        ns.update(zip("xy", module.symbols("x y")))
        ns["A"] = module.Symbol("A", commutative=False)
        try:
            return "ok", eval(source, ns)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    # polygamma has no number at -oo: SymPy raises, bela decides nothing.
    expected = ("ok", None) if "-oo" in source else run(sympy)
    assert run(sympy_bela) == expected, source
