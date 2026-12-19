"""``complex()``, ``float()`` and ``int()`` of numbers and numeric
expressions match SymPy's: the same Python value, including NaN parts and
the signs of every part (``repr`` alone hides a NaN's sign), or the same
exception."""

import math

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

EXPRS = [
    # `as_real_imag()` of nan is `(nan, nan)`: both parts are NaN.
    "nan",
    "S.NaN",
    "nan*I",
    "I*nan",
    "nan + I",
    "1 + I*nan",
    "nan + I*nan",
    "x + nan",
    "Float('nan')",
    "Float('nan')*I",
    "Float('nan') + I",
    "Float('nan') + Float('nan')*I",
    "zoo",
    "zoo*I",
    "zoo + 1",
    "1/S.Zero",
    "log(0)",
    # Infinities and ordinary numbers keep a zero imaginary part.
    "oo",
    "-oo",
    "I*oo",
    "-I*oo",
    "oo + I",
    "oo + I*oo",
    "oo - I*oo",
    "-oo + I*oo",
    "exp(oo)",
    "Float('inf')",
    "Float('-inf')",
    "Float('inf')*I",
    "Float('inf') - Float('inf')*I",
    "Float(1.5)",
    "Float(0)",
    "Float('-0.0')",
    "Float(1) + Float(0)*I",
    "Float('1e400')",
    "Rational(1, 3)",
    "Rational(1, 10**400)",
    "Integer(10)**400",
    "-Integer(10)**400",
    "Integer(10)**400*I",
    "S.Zero",
    "S.Half",
    "I",
    "-I",
    "2 + 3*I",
    "pi",
    "sqrt(2)",
    "sqrt(-2)",
    "exp(I)",
    "x",
]


# #28231 rejects non-comparable inputs before rounding. Keep the literal
# 1.14 diagnostics checked, rather than weakening exception comparison.
NAN_INT_ADOPTIONS = frozenset(
    [
        "nan",
        "S.NaN",
        "nan*I",
        "I*nan",
        "nan + I",
        "1 + I*nan",
        "nan + I*nan",
        "x + nan",
        "Float('nan')",
        "Float('nan')*I",
        "Float('nan') + I",
        "Float('nan') + Float('nan')*I",
    ]
)
COMPLEX_INT_ADOPTIONS = frozenset(
    [
        "zoo",
        "zoo*I",
        "zoo + 1",
        "1/S.Zero",
        "log(0)",
        "I*oo",
        "-I*oo",
        "oo + I",
        "oo + I*oo",
        "oo - I*oo",
        "-oo + I*oo",
        "Float('inf')*I",
        "Float('inf') - Float('inf')*I",
        "Integer(10)**400*I",
        "I",
        "-I",
        "2 + 3*I",
        "sqrt(-2)",
        "exp(I)",
    ]
)


def run(lib, src, conv):
    ns = public(lib)
    ns["x"] = lib.Symbol("x")
    e = eval(src, ns)
    try:
        v = conv(e)
    except Exception as ex:  # noqa: BLE001 - compare the error
        return ("error", type(ex).__name__, str(ex))
    parts = (v.real, v.imag) if isinstance(v, complex) else (v,)
    signs = (
        [math.copysign(1, p) for p in parts] if isinstance(v, (complex, float)) else []
    )
    return (type(v).__name__, repr(v), signs)


@pytest.mark.parametrize("conv", [complex, float, int], ids=lambda c: c.__name__)
@pytest.mark.parametrize("src", EXPRS)
def test_same_as_sympy(src, conv):
    expected = run(sympy, src, conv)
    if conv is int and src in NAN_INT_ADOPTIONS | COMPLEX_INT_ADOPTIONS:
        old_kind = "nan" if src in NAN_INT_ADOPTIONS else "complex"
        assert expected == ("error", "TypeError", f"Cannot convert {old_kind} to int")
        expected = (
            "error",
            "TypeError",
            "Cannot convert non-comparable expression to int",
        )
    assert run(sympy_bela, src, conv) == expected
