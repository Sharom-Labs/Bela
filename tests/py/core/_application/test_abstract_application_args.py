"""Abstract classes applied directly (``AppliedUndef(1, 2, 3)``,
``DefinedFunction(x)``, ``BooleanFunction(1, 2)``) are unevaluated
applications of that class, as in SymPy; ``Application.__new__`` calls a
user subclass's ``eval``; and objects rebuild from ``func(*args)``
(``WildFunction``, ``GroebnerBasis``, ``Wigner3j``)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

SETUP = """
from {m}.core.function import AppliedUndef, DefinedFunction, WildFunction, Application
from {m}.logic.boolalg import BooleanFunction, Boolean
from {m}.functions.combinatorial.factorials import MultiFactorial, CombinatorialFunction
from {m}.functions.elementary.miscellaneous import IdentityFunction
from {m}.sets.sets import EmptySet as EmptySetClass, UniversalSet as UniversalSetClass
from {m}.polys.polytools import GroebnerBasis
from {m}.physics.wigner import Wigner3j

class A(Application):
    @classmethod
    def eval(cls, *args):
        if args[0] == 0:
            return Integer(5)

class B(BooleanFunction):
    pass
"""

CASES = [
    "AppliedUndef(1, 2, 3)",
    "DefinedFunction(1, 2, 3)",
    "DefinedFunction(x, evaluate=False)",
    "BooleanFunction(1, 2, 3)",
    "MultiFactorial(x)",
    "CombinatorialFunction(x)",
    "IdentityFunction()",
    "EmptySetClass()",
    "UniversalSetClass()",
    "A(1, 2)",
    "A(0)",
    "A(0, evaluate=False)",
    "B(x, y)",
    "WildFunction('f')",
    "WildFunction(Symbol('f'))",
    "GroebnerBasis([x, y, z], x, y, z)",
    "GroebnerBasis([x*y - 1, x - z], x, y, z)",
    "groebner([x, y, z], Tuple(x, y, z))",
    "Poly(x + y, Tuple(x, y))",
    "Wigner3j(0, 0, 0, 0, 0, 0)",
    "Wigner3j(0, 0, 0, 0, 0, 0).doit()",
    "Wigner3j(x, 0, 0, 0, 0, 0).doit()",
    "Wigner3j(2, 6, 4, 0, 0, 0).doit()",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"))
    importlib.import_module(M.__name__ + ".physics.wigner")
    exec(SETUP.format(m=M.__name__), ns)  # noqa: S102 - the same classes over each module
    try:
        obj = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    args = obj.args
    rebuilt = None
    if args:
        rebuilt = obj.func(*args) == obj
    shown = (
        str(obj) if isinstance(obj, M.polys.polytools.GroebnerBasis) else M.srepr(obj)
    )
    return repr((shown, type(obj).__name__, [type(a).__name__ for a in args], rebuilt))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
