"""Printer methods and ``cse`` postprocessing that ``lambdify`` relies on,
against SymPy: mpmath's ``log1p``/``log2``, NumPy's ``DotProduct``,
numexpr's function table and implemented functions, and
``cse_release_variables`` over mutable matrices."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = {
    "mpmath-log1p": "MpmathPrinter().doprint(expm1(x*log1p(x)))",
    "mpmath-log2": "MpmathPrinter().doprint(log2(x) + 1)",
    "numpy-dot-col-col": "NumPyPrinter().doprint(DotProduct(A, A))",
    "numpy-dot-col-row": "NumPyPrinter().doprint(DotProduct(A, A.T))",
    "numpy-dot-row-col": "NumPyPrinter().doprint(DotProduct(A.T, A))",
    "numpy-dot-symbols": "NumPyPrinter().doprint(DotProduct(B, C))",
    "cse-release-matrix": (
        "str(cse([x + y, Matrix([x + y, (x + y)**2])],"
        " postprocess=cse_release_variables))"
    ),
    "numexpr-functions": "NumExprPrinter._numexpr_functions",
    "numexpr-implemented": (
        "NumExprPrinter().doprint(implemented_function("
        "Function('uf'), lambda a, b: 2*a*b + 1)(x, y))"
    ),
    "numexpr-unknown": "NumExprPrinter().doprint(Function('g')(x))",
    "cse-release-matrix-types": (
        "[type(v).__name__ for _, v in cse([Matrix([[x + y, (x + y)*z]])],"
        " postprocess=cse_release_variables)[0]]"
    ),
}


IMPORTS = [
    ("printing.pycode", "MpmathPrinter"),
    ("printing.numpy", "NumPyPrinter"),
    ("printing.lambdarepr", "NumExprPrinter"),
    ("utilities.lambdify", "implemented_function"),
    ("codegen.cfunctions", "expm1 log1p log2"),
    ("matrices.expressions.dotproduct", "DotProduct"),
    ("simplify.cse_main", "cse_release_variables"),
]


def run(M, src):
    ns = public(M)
    for module, names in IMPORTS:
        mod = import_module(f"{M.__name__}.{module}")
        ns.update({n: getattr(mod, n) for n in names.split()})
    x, y, z = M.symbols("x y z")
    ns.update(x=x, y=y, z=z, A=M.Matrix([x, y, z]))
    ns["B"] = M.MatrixSymbol("B", 3, 1)
    ns["C"] = M.MatrixSymbol("C", 1, 3)
    try:
        return eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("name", sorted(CASES))
def test_as_sympy(name, sympy_reference):
    src = CASES[name]
    want = sympy_reference.expected_value(
        ("lambdify-gap", src), lambda: run(sympy, src)
    )
    assert run(sympy_bela, src) == want
