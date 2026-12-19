"""print_python and python(): the printed program, and that it rebuilds the
expression when executed."""

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.python import print_python, python


def test_print_python_output(capsys):
    print_python(sympy_bela.Symbol("x") + 1)
    assert capsys.readouterr().out == python(sympy_bela.Symbol("x") + 1) + "\n"


@pytest.mark.parametrize(
    "expression",
    [
        "x+y",
        "Symbol('for')",
        "Symbol('x_{1}')",
        "Function('lambda')(x)",
        "Rational(1,3)",
    ],
)
def test_program_executes(expression):
    expr = sympy_bela.sympify(expression)
    namespace = dict(vars(sympy_bela))
    exec(python(expr), namespace)  # noqa: S102 - trusted fixture program under test
    assert namespace["e"] == expr
