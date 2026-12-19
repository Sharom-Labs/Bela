"""solve with a set of symbols, unit prefixes, solve_triangulated with
``extension``, and equality of expressions holding CRootOfs in different
generators, compared with SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "solve([x - 1, x], {y, x}, set=True)",
    "solve([x - 1, y], {y, x}, set=True)",
    "solve([x - 1, y], {y, x})",
    "solve(8*kilo*newton + x + y, x)",
    (
        "solve_triangulated([x**2 + y + z - 1, x + y**2 + z - 1, x + y + z**2 - 1],"
        " x, y, z, extension=True)"
    ),
    "2*exp(x*CRootOf(x**5 + 11*x - 2, 0)) == 2*exp(x*CRootOf(y**5 + 11*y - 2, 0))",
    "hash(exp(CRootOf(x**3 - x - 1, 0))) == hash(exp(CRootOf(y**3 - y - 1, 0)))",
    "exp(CRootOf(x**3 - x - 1, 0)) == exp(CRootOf(y**3 - y - 1, 1))",
    "CRootOf(x**3 - x - 1, 0) + x == CRootOf(y**3 - y - 1, 0) + x",
]


@pytest.mark.parametrize("source", CASES)
def test_solve_symbol_sets_and_rootof_equality(source, sympy_reference):
    def run(module):
        from importlib import import_module

        ns = public(module)
        ns.update(public(import_module(f"{module.__name__}.physics.units")))
        polysys = import_module(f"{module.__name__}.solvers.polysys")
        ns["solve_triangulated"] = polysys.solve_triangulated
        ns.update(zip("xyz", module.symbols("x y z")))
        try:
            return "ok", str(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_solve_symbol_sets_and_rootof_equality", source),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, source
