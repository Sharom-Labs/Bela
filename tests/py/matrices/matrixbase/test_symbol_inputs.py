"""MatrixBase's list-input expansion, checked against live SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "Matrix([X,Y])",
    "ImmutableMatrix([X,Y])",
    "Matrix([[X,Y]])",
    "ImmutableMatrix([[X,Y]])",
    "Matrix((X,Y))",
    "Matrix([(X,Y)])",
    "Matrix([A])",
    "Matrix([[A]])",
    "Matrix([X,Y.T])",
    "Matrix([X,[1,2]])",
    "Matrix([[X,Matrix([[1,2]])]])",
    "Matrix([BlockMatrix([[A,A]])])",
    "Matrix([[BlockMatrix([[A,A]])]])",
    "Matrix([X,Y],evaluate=False)",
    "Matrix([[X,Y]],evaluate=False)",
    'Matrix([MatrixSymbol("Z",n,m)])',
]


def run(M, code):
    ns = {
        name: getattr(M, name)
        for name in ["Matrix", "ImmutableMatrix", "MatrixSymbol", "BlockMatrix"]
    }
    ns.update(n=M.Symbol("n", integer=True), m=M.Symbol("m", integer=True))
    ns.update(
        X=M.MatrixSymbol("X", 1, 2),
        Y=M.MatrixSymbol("Y", 1, 2),
        A=M.MatrixSymbol("A", 2, 2),
    )
    try:
        value = eval(code, ns)
    except (ValueError, TypeError, AttributeError) as error:
        return type(error).__name__, str(error)
    return M.srepr(value)


@pytest.mark.parametrize("code", CASES)
def test_matrix_symbol_list_inputs_match_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)


def custom_expansion(M, explicit_constructor=False):
    calls = []

    class CustomSymbol(M.MatrixSymbol):
        if explicit_constructor:

            def __new__(cls, name, n, m):
                from importlib import import_module

                Str = import_module(M.__name__ + ".core.symbol").Str
                return M.Basic.__new__(cls, Str(name), M.S(n), M.S(m))

            @property
            def shape(self):
                return self.args[1:]

        def as_explicit(self):
            calls.append(self.name)
            return M.ImmutableMatrix([[1, 2]])

    value = M.Matrix([CustomSymbol("X", 1, 2), CustomSymbol("Y", 1, 2)])
    return M.srepr(value), calls


def test_matrix_symbol_expansion_preserves_overrides():
    assert custom_expansion(sympy_bela, True) == custom_expansion(sympy, True)


def test_inherited_matrix_symbol_constructor_preserves_overrides():
    assert custom_expansion(sympy_bela) == custom_expansion(sympy)
