"""The integral transforms (``sympy.integrals.transforms``) against SymPy:
results, strips, conditions and the unevaluated forms."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

from just.fuzzing._fuzz_allow import normalize


def run(module, source):
    ns = public(module)
    transforms = importlib.import_module(module.__name__ + ".integrals.transforms")
    ns.update(public(transforms))
    for name in ["x", "s", "a", "b", "t", "w", "k", "nu", "beta", "rho"]:
        ns[name] = module.Symbol(name)
    ns["f"] = module.Function("f")
    ns["bpos"] = module.Symbol("b", positive=True)
    try:
        value = eval(source, ns)
    except Exception as e:  # noqa: BLE001
        return ("raises", type(e).__name__, str(e))
    return normalize(module.srepr(value))


@pytest.mark.parametrize(
    "source",
    [
        # IntegralTransform.doit: linearity, unevaluated forms
        "mellin_transform(a*f(x), x, s)",
        "mellin_transform(1/(1 - x), x, s)",
        "mellin_transform(exp(-x), x, s, noconds=True)",
        "mellin_transform(exp(-x) + x**nu*Heaviside(1 - x), x, s)",
        "mellin_transform(exp(-x) + exp(-1/x), x, s)",
        "mellin_transform(f(x), x, s, needeval=True)",
        "mellin_transform(exp(-x), x, s, simplify=False)",
        # _mellin_transform's strips
        # the inverse transform: strips with an end to infer, as_meijerg
        "inverse_mellin_transform(gamma(s), s, x, (0, oo))",
        "inverse_mellin_transform(gamma(s), s, x, (0, oo), as_meijerg=True)",
        "inverse_mellin_transform(1/(s**2 - 1), s, x, (-1, 1))",
        "inverse_mellin_transform(gamma(beta)*gamma(1 - beta - s)/gamma(1 - s), s, x, (-oo, None))",
        "inverse_mellin_transform(pi/cos(pi*s), s, x, (0, S.Half))",
        "inverse_mellin_transform(f(s), s, x, (a, b))",
        "inverse_mellin_transform(log(s), s, x, (0, oo), needeval=True)",
        "inverse_mellin_transform(gamma(s), s, x, (0, oo), noconds=False)",
        # Fourier, sine, cosine and Hankel transforms
        "fourier_transform(f(x), x, k)",
        "fourier_transform(exp(-x**2), x, k)",
        "fourier_transform(exp(-x**2), x, k, noconds=False)",
        "inverse_fourier_transform(sqrt(pi)*exp(-(pi*k)**2), k, x)",
        "hankel_transform(1/x, x, k, 0)",
        "hankel_transform(1/x**nu, x, k, 0)",
        "inverse_hankel_transform(1/k, k, x, 0)",
        # the transform objects
        "sorted(map(str, (a*MellinTransform(f(x), x, s)).free_symbols))",
        "sorted(map(str, HankelTransform(f(x), x, k, nu).free_symbols))",
        "str(InverseMellinTransform(f(s), s, x, a, b).rewrite('Integral'))",
        "FourierTransform(f(x), x, k).rewrite('Integral')",
        "SineTransform(f(t), t, w).rewrite(Integral)",
        "HankelTransform(f(x), x, k, nu).rewrite('Integral')",
        "InverseMellinTransform(f(s), s, x, None, b).fundamental_strip",
        "(MellinTransform(f(x), x, s).is_Function, MellinTransform._name)",
        # calculus and printing of the unevaluated transforms
        "MellinTransform(exp(-x), x, s).diff(s)",
        "MellinTransform(exp(-a*x), x, s).diff(a)",
        "MellinTransform(exp(-x), x, s).subs(s, 2)",
        "MellinTransform(exp(-x), x, s).evalf()",
        "MellinTransform(exp(-x), x, s).is_real",
        "latex(MellinTransform(exp(-x), x, s))",
        "latex(InverseMellinTransform(f(s), s, x, a, b))",
        "latex(InverseFourierTransform(f(k), k, x))",
        "latex(CosineTransform(f(t), t, w))",
        "latex(HankelTransform(f(x), x, k, nu))",
        "pretty(MellinTransform(exp(-x), x, s))",
    ],
)
def test_transform_same_as_sympy(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_transform_same_as_sympy", source), lambda: run(sympy, source)
    )
    assert run(sympy_bela, source) == expected, source


@pytest.mark.parametrize(
    "source",
    [
        "inverse_mellin_transform(log(s), s, x, (0, oo), needeval=True)",
        "mellin_transform(f(x), x, s, needeval=True)",
        "hankel_transform(f(x), x, k, 0)",
        "hankel_transform(exp(x), x, k, 0)",
    ],
)
def test_transform_error_same_as_sympy(source, sympy_reference):
    def run(module):
        transforms = importlib.import_module(module.__name__ + ".integrals.transforms")
        ns = public(module)
        ns.update(public(transforms))
        for name in ["x", "s", "k"]:
            ns[name] = module.Symbol(name)
        ns["f"] = module.Function("f")
        try:
            eval(source, ns)
        except transforms.IntegralTransformError as e:
            return (
                "IntegralTransformError",
                isinstance(e, NotImplementedError),
                str(e),
            )
        return "no error"

    expected = sympy_reference.expected_value(
        ("test_transform_error_same_as_sympy", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, source


@pytest.mark.parametrize("sign", [1, -1])
def test_held_sine_transform_preserves_the_float_magnitude(sign):
    x, k = sympy_bela.symbols("x k")
    half = sympy_bela.Float("0.5")
    assert sympy_bela.sine_transform(sign * half, x, k) == sign * sympy_bela.SineTransform(
        half, x, k
    )
