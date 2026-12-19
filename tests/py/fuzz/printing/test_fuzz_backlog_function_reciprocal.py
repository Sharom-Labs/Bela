"""Backend rendering of negative function powers uses the positive-power printer."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def test_fuzzer_minimized_reciprocal():
    def result(module):
        x = module.Symbol("x")
        return module.latex(module.sec(x) ** -2)

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize("function", ["sec", "csc", "sin", "log", "asin", "besselj"])
@pytest.mark.parametrize("exponent", [(-2, 1), (-3, 1), (-2, 3)])
def test_negative_function_power(function, exponent):
    def result(module):
        x = module.Symbol("x")
        args = (0, x) if function == "besselj" else (x,)
        base = getattr(module, function)(*args)
        power = module.Pow(base, module.Rational(*exponent), evaluate=False)
        return module.latex(power)

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize(
    "settings",
    [
        {"root_notation": False},
        {"fold_frac_powers": True},
        {"fold_short_frac": True},
        {"inv_trig_style": "power"},
    ],
)
@pytest.mark.parametrize("exponent", [(-1, 1), (-2, 1), (-1, 2), (-2, 3)])
def test_negative_function_power_settings(settings, exponent):
    def result(module):
        x = module.Symbol("x")
        return module.latex(
            module.Pow(module.asin(x), module.Rational(*exponent), evaluate=False),
            **settings,
        )

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize("kind", ["symbol", "sum", "abs"])
def test_negative_power_nontrig_controls(kind):
    def result(module):
        x = module.Symbol("x")
        bases = {"symbol": x, "sum": x + 1, "abs": module.Abs(x)}
        return module.latex(module.Pow(bases[kind], -2, evaluate=False))

    assert result(sympy_bela) == result(sympy)
