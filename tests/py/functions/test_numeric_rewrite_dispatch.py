"""A numeric rewrite starts from its existing node, not its constructor."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("value", ["-1.0", "0.0", "0.5", "1.0", "2.0", "3.5"])
def test_dirichlet_eta_float(precision, value):
    def run(module):
        try:
            return module.srepr(module.dirichlet_eta(module.Float(value, precision)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("name", ["jn", "yn", "hn1", "hn2"])
@pytest.mark.parametrize("order", [0, 2])
@pytest.mark.parametrize("precision", [5, 15, 30])
def test_spherical_numeric_rewrite(name, order, precision):
    def run(module):
        try:
            return module.srepr(
                getattr(module, name)(order, module.Float("0.5", precision))
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
