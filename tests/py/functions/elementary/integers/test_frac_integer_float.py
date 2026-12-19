"""Integer-valued mpfs need no expanded floor integer to compute frac."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("digits", [5, 15, 30, 60])
@pytest.mark.parametrize(
    "source",
    [
        "Float(0,d)",
        "Float(2**200,d)",
        "-Float(2**200,d)",
        'Float("0.5",d)',
        'Float("-2.5",d)',
        "I*Float(2**200,d)",
        "-I*Float(2**200,d)",
        'Float("2.5",d)+I*Float(2**200,d)',
        'Float(2**200,d)+I*Float("-2.5",d)',
    ],
)
def test_frac_integer_float(source, digits):
    def run(module):
        env = public(module)
        env["d"] = digits
        return module.srepr(module.frac(eval(source, env)))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "source",
    [
        'exp(Float("2.0e+10",5))',
        'Float("3.14159",30)**Float("2.0e+10")',
    ],
)
def test_frac_huge_integer_float(source):
    # Both oracle results are Integer(0) in the original differential
    # corpus. Avoid repeatedly allocating its multi-GB floor integers here.
    value = eval(source, public(sympy_bela))
    assert sympy_bela.frac(value) == sympy_bela.S.Zero
    assert sympy_bela.frac(-value) == sympy_bela.S.Zero
    assert sympy_bela.frac(sympy_bela.I * value) == sympy_bela.S.Zero
