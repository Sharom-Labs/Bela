"""Powers of zero: Zero._eval_power distinguishes finite negative
coefficients from -oo, and an unevaluated inverse of known zero is not
purely real (SymPy #28956)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("symbol", ["x", "r", "p", "n"])
@pytest.mark.parametrize(
    "coefficient",
    ["oo", "-oo", "zoo", "nan", "-2", "2", "I", "-I", 'Float("-0.5")', "0"],
)
@pytest.mark.parametrize("unevaluated", [False, True])
def test_zero_power_infinite_coefficient(symbol, coefficient, unevaluated):
    def run(module):
        env = public(module)
        env.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            p=module.Symbol("p", positive=True),
            n=module.Symbol("n", negative=True),
        )
        try:
            c = eval(coefficient, env)
            power = module.Mul(c, env[symbol], evaluate=not unevaluated)
            return "ok", module.srepr(module.S.Zero**power)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy), (symbol, coefficient, unevaluated)


def test_inverse_of_zero_components():
    assert sympy_bela.Pow(sympy_bela.S.Zero, -1, evaluate=False).as_real_imag() == (
        sympy_bela.nan,
        sympy_bela.nan,
    )
    x = sympy_bela.Symbol("x", real=True)
    assert sympy_bela.Pow(x, -1, evaluate=False).as_real_imag() == (1 / x, sympy_bela.S.Zero)
    # Evaluating the singular expression gives complex infinity, whose
    # components provide the independent undefined-value certificate.
    assert sympy_bela.zoo.as_real_imag() == (sympy_bela.nan, sympy_bela.nan)


@pytest.mark.parametrize("exponent", [-1, -2, -3, -20])
@pytest.mark.parametrize("symbolic_zero", [False, True])
@pytest.mark.parametrize("deep", [False, True])
def test_negative_integer_power_of_known_zero(exponent, symbolic_zero, deep):
    base = sympy_bela.Symbol("z", zero=True) if symbolic_zero else sympy_bela.S.Zero
    value = sympy_bela.Pow(base, exponent, evaluate=False)
    assert value.as_real_imag(deep=deep) == (sympy_bela.nan, sympy_bela.nan)


@pytest.mark.parametrize("source", ["0", "2", "-2", "I", "1+I", "x"])
@pytest.mark.parametrize("exponent", [-2, -1, 0, 1, 2])
def test_zero_power_components_controls(source, exponent):
    x, oldx = sympy_bela.Symbol("x", real=True), sympy.Symbol("x", real=True)
    base = eval(source, {"I": sympy_bela.I, "x": x})
    oldbase = eval(source, {"I": sympy.I, "x": oldx})
    value = sympy_bela.Pow(base, exponent, evaluate=False)
    old = sympy.Pow(oldbase, exponent, evaluate=False)
    if source == "0" and exponent < 0:
        assert value.as_real_imag() == (sympy_bela.nan, sympy_bela.nan)
    else:
        assert tuple(map(sympy_bela.srepr, value.as_real_imag())) == tuple(
            map(sympy.srepr, old.as_real_imag())
        )
