"""Constant method values retain their original runtime kinds and binding."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import S, symbols

manual = importlib.import_module("sympy_bela.sympy.integrals.manualintegrate")
transforms = importlib.import_module("sympy_bela.sympy.integrals.transforms")


def test_atomic_unbound_does_not_dispatch():
    x = symbols("x")
    rule = manual.DontKnowRule(x, x)
    assert rule.contains_dont_know() is True
    assert manual.AtomicRule.contains_dont_know(rule) is False
    with pytest.raises(TypeError, match="abstract"):
        manual.AtomicRule(x, x)


@pytest.mark.parametrize(
    "name, method, kind, check",
    [
        ("FourierTransform", "a", int, "v == 1"),
        ("InverseFourierTransform", "a", int, "v == 1"),
        ("FourierTransform", "b", None, "v == -2*pi"),
        ("SineTransform", "a", None, "simplify(v**2 - 2/pi) == 0"),
    ]
    + [
        (name, "b", type(S.One), "v == 1")
        for name in (
            "SineTransform",
            "InverseSineTransform",
            "CosineTransform",
            "InverseCosineTransform",
        )
    ],
)
def test_normalization_kinds(name, method, kind, check):
    x, k = symbols("x k")
    f = sympy_bela.Function("f")
    value = getattr(getattr(transforms, name)(f(x), x, k), method)()
    assert eval(check, {"v": value, "pi": sympy_bela.pi, "simplify": sympy_bela.simplify})
    if kind is not None:
        assert type(value) is kind
