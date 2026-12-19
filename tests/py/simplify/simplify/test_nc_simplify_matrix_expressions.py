"""nc_simplify of matrix expressions and doit(inv_expand=False), compared
with SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "nc_simplify(2*A*B*A*B)",
    "nc_simplify(A)",
    "MatPow(MatMul(C, MatPow(B, -1), A), -1).doit(inv_expand=False)",
    "MatMul(Inverse(A*B), C).doit(inv_expand=False)",
    "MatMul(Inverse(A*B), C).doit()",
    "(A*B).I.doit(inv_expand=False)",
]


@pytest.mark.parametrize("source", CASES)
def test_nc_simplify_matrix_expressions(source, sympy_reference):
    def run(module):
        from importlib import import_module

        ns = public(module)
        ns["nc_simplify"] = import_module(
            f"{module.__name__}.simplify.simplify"
        ).nc_simplify
        x = ns["x"] = module.Symbol("x")
        for name in "ABC":
            ns[name] = module.MatrixSymbol(name, x, x)
        try:
            return "ok", str(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_nc_simplify_matrix_expressions", source),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source
