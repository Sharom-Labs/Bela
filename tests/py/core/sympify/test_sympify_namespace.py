"""A sympy.* module name alone must not trigger oracle expression conversion."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("strict", [False, True])
def test_arbitrary_sympy_namespace_object(strict):
    class Fixture:
        def __str__(self):
            return "x"

    Fixture.__module__ = "sympy.custom_fixtures"
    obj = Fixture()

    def run(M):
        try:
            return M.srepr(M.sympify(obj, strict=strict))
        except M.SympifyError as error:
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "source",
    [
        'sympy.Symbol("x")+sympy.sin(sympy.Symbol("y"))',
        "sympy.Rational(2,3)",
        "sympy.Matrix([[1,2],[3,4]])",
        'sympy.Dummy("x")',
    ],
)
def test_real_oracle_conversion_preserved(source):
    value = eval(source, {"sympy": sympy})
    expected = sympy.sympify(value, strict=True)
    actual = sympy_bela.sympify(value, strict=True)
    assert sympy_bela.srepr(actual) == sympy.srepr(expected)


def test_real_ground_rational_conversion():
    from sympy.polys.domains.groundtypes import PythonRational

    value = PythonRational(2, 6)
    assert sympy_bela.srepr(sympy_bela.sympify(value, strict=True)) == sympy.srepr(
        sympy.sympify(value, strict=True)
    )
