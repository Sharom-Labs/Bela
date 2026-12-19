"""SymPy's core class hierarchy over bela expressions.

Every expression is an instance of the class SymPy would give it (``Add``,
``Symbol``, ``Integer``, ``sin``, ...), with the same base classes, so
``isinstance`` checks, ``e.func``, ``e.args`` and the ``is_*`` flags work
as in SymPy. The classes hold no state of their own: each is a subclass of
the native ``Base`` handle, and Rust creates the instance of the right
class whenever it returns an expression.

The namespace is ``sympy.core``'s. The names SymPy defines elsewhere but
bela keeps in core for now (the Boolean classes and functions of
``sympy.logic.boolalg``, ...) are imported from the core module that
defines them.
"""

# The modules load in a fixed order: each one imports the next before it
# imports the names it uses from the modules after it, so importing the
# first loads them all, in order; _registry (registering the classes with
# the engine) comes last.
from sympy_bela.core import facts  # noqa: F401

# isort: split
from sympy_bela.core import _registry  # noqa: F401

# isort: split
from sympy_bela.core import (  # noqa: F401 (the modules, as package attributes)
    add,
    basic,
    cache,
    containers,
    decorators,
    evalf,
    expr,
    exprtools,
    function,
    intfunc,
    mod,
    mul,
    numbers,
    operations,
    parameters,
    power,
    relational,
    singleton,
    sorting,
    symbol,
    traversal,
)
from sympy_bela.core.add import Add
from sympy_bela.core.basic import Atom, Basic
from sympy_bela.core.cache import cacheit
from sympy_bela.core.containers import Tuple
from sympy_bela.core.evalf import N, PrecisionExhausted
from sympy_bela.core.expr import AtomicExpr, Expr, UnevaluatedExpr
from sympy_bela.core.exprtools import factor_nc, factor_terms, gcd_terms
from sympy_bela.core.function import (
    Derivative,
    Function,
    FunctionClass,
    PoleError,
    Subs,
    WildFunction,
    count_ops,
    diff,
    expand,
    expand_complex,
    expand_func,
    expand_log,
    expand_mul,
    expand_multinomial,
    expand_power_base,
    expand_power_exp,
    expand_trig,
)
from sympy_bela.core.intfunc import (
    igcd,
    ilcm,
    integer_log,
    integer_nthroot,
    mod_inverse,
    num_digits,
)
from sympy_bela.core.mod import Mod
from sympy_bela.core.mul import Mul
from sympy_bela.core.numbers import (
    Float,
    Integer,
    Number,
    NumberSymbol,
    Rational,
    comp,
    seterr,
)
from sympy_bela.core.parameters import evaluate
from sympy_bela.core.power import Pow
from sympy_bela.core.relational import (
    Eq,
    Equality,
    Ge,
    GreaterThan,
    Gt,
    Le,
    LessThan,
    Lt,
    Ne,
    Rel,
    StrictGreaterThan,
    StrictLessThan,
    Unequality,
)
from sympy_bela.core.singleton import S
from sympy_bela.core.sorting import default_sort_key, ordered
from sympy_bela.core.symbol import Dummy, Symbol, Wild, symbols, var
from sympy_bela.core.sympify import SympifyError, sympify
from sympy_bela.core.traversal import (
    bottom_up,
    postorder_traversal,
    preorder_traversal,
    use,
)
from sympy_bela.kind import BooleanKind, NumberKind, UndefinedKind

RealNumber = Float

# As in SymPy, the package's constants are the singletons (the classes are
# in sympy_bela.core.numbers).
E = S.Exp1
I = S.ImaginaryUnit
nan = S.NaN
oo = S.Infinity
pi = S.Pi
zoo = S.ComplexInfinity
EulerGamma = S.EulerGamma
Catalan = S.Catalan
GoldenRatio = S.GoldenRatio
TribonacciConstant = S.TribonacciConstant

#: sympy.core's names bela defines outside core, loaded on first use
#: (their modules import core).
_ELSEWHERE = {
    "AlgebraicNumber": "sympy_bela.polys.numberfields.algebraicnumber",
    "Dict": "sympy_bela.containers",
    "Lambda": "sympy_bela.lambda_function",
    "nfloat": "sympy_bela.simplify.simplify",
    "arity": "sympy_bela.core.function",
    "check_assumptions": "sympy_bela.core.assumptions",
    "common_assumptions": "sympy_bela.core.assumptions",
    "failing_assumptions": "sympy_bela.core.assumptions",
    "prod": "sympy_bela.core.mul",
    "trailing": "sympy_bela.core.intfunc",
    "vectorize": "sympy_bela.core.multidimensional",
}


def __getattr__(name):
    module = _ELSEWHERE.get(name)
    if module is None:
        # A name (or submodule) the deferred part of ``import sympy_bela`` adds
        # (see sympy_bela._deferred).
        import sys

        deferred = sys.modules.get("sympy_bela._deferred")
        if deferred is not None and deferred.load() and name in globals():
            return globals()[name]
        raise AttributeError(f"module 'sympy_bela.core' has no attribute {name!r}")
    import importlib

    value = getattr(importlib.import_module(module), name)
    globals()[name] = value
    return value


# sympy.core's __all__.
__all__ = [
    "Add",
    "AlgebraicNumber",
    "Atom",
    "AtomicExpr",
    "Basic",
    "BooleanKind",
    "Catalan",
    "Derivative",
    "Dict",
    "Dummy",
    "E",
    "Eq",
    "Equality",
    "EulerGamma",
    "Expr",
    "Float",
    "Function",
    "FunctionClass",
    "Ge",
    "GoldenRatio",
    "GreaterThan",
    "Gt",
    "I",
    "Integer",
    "Lambda",
    "Le",
    "LessThan",
    "Lt",
    "Mod",
    "Mul",
    "N",
    "Ne",
    "Number",
    "NumberKind",
    "NumberSymbol",
    "PoleError",
    "Pow",
    "PrecisionExhausted",
    "Rational",
    "RealNumber",
    "Rel",
    "S",
    "StrictGreaterThan",
    "StrictLessThan",
    "Subs",
    "Symbol",
    "SympifyError",
    "TribonacciConstant",
    "Tuple",
    "UndefinedKind",
    "Unequality",
    "UnevaluatedExpr",
    "Wild",
    "WildFunction",
    "arity",
    "bottom_up",
    "cacheit",
    "check_assumptions",
    "common_assumptions",
    "comp",
    "count_ops",
    "default_sort_key",
    "diff",
    "evalf",
    "evaluate",
    "expand",
    "expand_complex",
    "expand_func",
    "expand_log",
    "expand_mul",
    "expand_multinomial",
    "expand_power_base",
    "expand_power_exp",
    "expand_trig",
    "factor_nc",
    "factor_terms",
    "failing_assumptions",
    "gcd_terms",
    "igcd",
    "ilcm",
    "integer_log",
    "integer_nthroot",
    "mod_inverse",
    "nan",
    "nfloat",
    "num_digits",
    "oo",
    "ordered",
    "pi",
    "postorder_traversal",
    "preorder_traversal",
    "prod",
    "seterr",
    "symbols",
    "sympify",
    "trailing",
    "use",
    "var",
    "vectorize",
    "zoo",
]
