"""Conversion between bela and SymPy expressions.

Both directions are memoized by node, so shared subexpressions stay shared and
the cost is proportional to the number of distinct subexpressions, not the
size of the written-out tree.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _core
import sympy_bela._sympy_bela.core.symbol as _symbol

_FUNCS = {
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "sinh",
    "cosh",
    "tanh",
    "exp",
    "log",
    "Abs",
    "asinh",
    "acosh",
    "atanh",
    "re",
    "im",
    "conjugate",
    "adjoint",
    "transpose",
    "arg",
    "sign",
    "cot",
    "coth",
    "acot",
    "acoth",
    "sec",
    "csc",
    "sech",
    "csch",
    "asec",
    "acsc",
    "asech",
    "acsch",
    "floor",
    "ceiling",
    "frac",
    "Mod",
    "jacobi",
    "gegenbauer",
    "chebyshevt",
    "chebyshevu",
    "chebyshevt_root",
    "chebyshevu_root",
    "legendre",
    "assoc_legendre",
    "hermite",
    "hermite_prob",
    "laguerre",
    "assoc_laguerre",
}


# SymPy class names of the constants, which are also their `sympy.S` names.
_SPECIALS = {
    "BooleanFalse",
    "BooleanTrue",
    "ComplexInfinity",
    "NaN",
    "Infinity",
    "NegativeInfinity",
    "ImaginaryUnit",
    "Pi",
    "Exp1",
    "EulerGamma",
    "Catalan",
    "GoldenRatio",
    "TribonacciConstant",
}


def from_sympy(expr):
    """Convert a SymPy expression (or a list of them) to bela.

    Supports numbers, symbols, ``Add``, ``Mul``, ``Pow``, the constants
    (``I``, ``pi``, ``E``, ``oo``, ``zoo``, ``nan``) and the built-in functions. Floats are converted to 64-bit floats.
    """
    import sympy

    if isinstance(expr, (list, tuple)):
        return type(expr)(from_sympy(e) for e in expr)
    if isinstance(expr, sympy.MatrixBase):
        from sympy_bela import matrices

        cls = (
            matrices.ImmutableDenseMatrix
            if isinstance(expr, sympy.ImmutableDenseMatrix)
            else matrices.MutableDenseMatrix
        )
        return cls(expr.rows, expr.cols, [from_sympy(e) for e in expr])

    memo: dict[int, object] = {}
    keep = []  # keep converted SymPy objects alive so ids stay unique
    stack = [(sympy.sympify(expr), False)]
    while stack:
        e, expanded = stack.pop()
        if id(e) in memo:
            continue
        if not expanded and e.args and not e.is_Number:
            stack.append((e, True))
            stack.extend((a, False) for a in e.args if id(a) not in memo)
            continue
        keep.append(e)
        memo[id(e)] = _convert_node(
            sympy, e, [memo[id(a)] for a in e.args] if e.args else []
        )
    return memo[id(keep[-1])]


def class_from_sympy(cls):
    """The bela class of a SymPy expression class: ``sin``, ``Function("f")``."""
    import importlib

    from sympy.core.function import UndefinedFunction

    if isinstance(cls, UndefinedFunction):
        return _undefined_function(cls)
    module, name = cls.__module__, cls.__name__
    if module.startswith("sympy."):
        try:
            found = getattr(importlib.import_module("sympy_bela" + module[5:]), name)
        except (ImportError, AttributeError):
            found = None
        if isinstance(found, type):
            return found
    raise NotImplementedError(f"cannot convert the class {name} to sympy_bela yet")


def _undefined_function(cls):
    from sympy_bela.core.function import UndefinedFunction

    given = getattr(cls, "_explicit_class_assumptions", {})
    return UndefinedFunction(cls.__name__, **given)


_MATRIX_SCALARS = ("MatrixElement", "Trace", "Determinant", "Permanent", "DotProduct")


def _sympy_matrix_class(sympy, e):
    """The class name of a SymPy matrix node (a matrix expression, an
    explicit immutable matrix inside one, or a scalar over matrices)."""
    name = type(e).__name__
    if isinstance(e, sympy.matrices.expressions.MatrixExpr) or name in _MATRIX_SCALARS:
        return name
    return None


def _convert_node(sympy, e, args):
    if e.is_Integer:
        return _core.Integer(int(e))
    if e.is_Rational:
        return _core.Rational(int(e.p), int(e.q))
    if e.is_Float:
        from sympy_bela.core.numbers import Float

        if not e:
            return Float(0, precision=e._prec)
        return Float(e._mpf_, precision=e._prec)
    if e.is_Dummy:
        return _symbol._rebuild_dummy(e.name, e.dummy_index, dict(e._assumptions_orig))
    if e.is_Symbol:
        return _symbol._rebuild_symbol(e.name, dict(e._assumptions_orig))
    for name in (
        "zoo",
        "nan",
        "oo",
        "-oo",
        "I",
        "pi",
        "E",
        "EulerGamma",
        "Catalan",
        "GoldenRatio",
        "TribonacciConstant",
    ):
        if e is sympy.sympify(name):
            return _core.special(name)
    matrix = _sympy_matrix_class(sympy, e)
    if matrix is not None:
        import sympy_bela._sympy_bela as _r

        return _r._mat_new(matrix, list(args), False, False)
    if isinstance(e, sympy.core.symbol.Str):
        from sympy_bela.strings import Str

        return Str(e.name)
    if e.is_Add:
        return _core.add(args)
    if e.is_Mul:
        return _core.mul(args)
    if e.is_Pow:
        return _core.pow(*args)
    name = type(e).__name__
    if isinstance(e, (sympy.Tuple, sympy.Order, sympy.Limit)):
        from sympy_bela.core.containers import Tuple
        from sympy_bela.series import Limit, Order

        if isinstance(e, sympy.Tuple):
            return Tuple(*args)
        if isinstance(e, sympy.Order):
            return Order(args[0], *[tuple(t.args) for t in args[1:]])
        return Limit(args[0], args[1], args[2], str(e.args[3]))
    if isinstance(e, sympy.core.function.AppliedUndef):
        return _undefined_function(type(e))(*args, evaluate=False)
    # Not a user's class that happens to have such a name.
    if name in _FUNCS and type(e).__module__.startswith("sympy."):
        return _core.func(name, args)
    raise NotImplementedError(f"cannot convert {type(e).__name__} to sympy_bela yet")


def conversion(expr):
    """The ``_sympy_`` method of `expr`, by which other packages convert it.

    There is none while bela stands in for SymPy: `expr` then is a SymPy object
    itself, and a package that converts until nothing is left to convert, as
    symengine does, would not end.
    """
    import sys
    from functools import partial

    from sympy_bela._sympy_alias import _Finder

    if any(isinstance(finder, _Finder) for finder in sys.meta_path):
        raise AttributeError(
            f"{type(expr).__name__!r} object has no attribute '_sympy_'",
            name="_sympy_",
            obj=expr,
        )
    return partial(to_sympy, expr)


def to_sympy(expr, *, evaluate: bool = False):
    """Convert a bela expression (or a list of them) to SymPy.

    With ``evaluate=False`` (the default) the SymPy expression has the same
    structure as the bela one. With ``evaluate=True`` SymPy re-applies its own
    automatic simplification, which may distribute numbers over sums and so
    duplicate subexpressions.
    """
    import sympy

    if getattr(expr, "is_Matrix", False) and not isinstance(expr, _core.Base):
        from sympy_bela import matrices

        cls = (
            sympy.ImmutableDenseMatrix
            if isinstance(expr, matrices.ImmutableDenseMatrix)
            else sympy.MutableDenseMatrix
        )
        return cls(expr.rows, expr.cols, to_sympy(list(expr), evaluate=evaluate))

    single = isinstance(expr, _core.Base)
    roots = [expr] if single else list(expr)
    # By object: equal nodes may be different objects (as SymPy's symbols
    # with other given assumptions), which convert to different objects.
    # Roots that are not bela objects (Python numbers) are found by value.
    memo: dict = {}
    by_value: dict = {}
    nodes = _core.post_order(roots)
    for node in nodes:
        # After `clear_cache()`, an argument may be an older object of its node.
        args = [memo[id(a)] if id(a) in memo else by_value[a] for a in node.args]
        memo[id(node)] = _build_sympy(sympy, node, args, evaluate)
        by_value.setdefault(node, memo[id(node)])
    out = [memo[id(r)] if id(r) in memo else by_value[r] for r in roots]
    return out[0] if single else type(expr)(out)


def _build_sympy(sympy, node, args, evaluate):
    kind = node._kind
    if kind == "Integer":
        return sympy.Integer(node._p)
    if kind == "Rational":
        return sympy.Rational(node._p, node._q)
    if kind == "Float":
        if node.is_zero:
            return sympy.Float(0, precision=node._float_prec)
        return sympy.Float._new(node._float_mpf, node._float_prec)
    if kind == "Symbol":
        if node._dummy_index is not None:
            return sympy.Dummy(node._name, node._dummy_index, **node._assumptions_orig)
        return sympy.Symbol(node._name, **node._assumptions_orig)
    if kind in _SPECIALS:
        return getattr(sympy.S, kind)
    if kind == "Add":
        return sympy.Add(*args, evaluate=evaluate)
    if kind == "Mul":
        return sympy.Mul(*args, evaluate=evaluate)
    if kind == "Pow":
        return sympy.Pow(*args, evaluate=evaluate)
    if kind == "Function":
        return getattr(sympy, node._name)(*args, evaluate=evaluate)
    if kind == "UserFunction":
        head = node._head
        if not head.is_undefined:
            raise NotImplementedError(
                f"cannot convert the user function {head.name} to sympy"
            )
        return sympy.Function(head.name, **head.given)(*args, evaluate=evaluate)
    cls = type(node).__name__
    if cls == "Tuple":
        return sympy.Tuple(*args)
    if cls == "Str":
        return sympy.core.symbol.Str(node.name)
    if getattr(node, "is_Matrix", False) or cls in _MATRIX_SCALARS:
        import sympy.matrices.expressions as mexpr

        if cls == "ImmutableDenseMatrix":
            return sympy.ImmutableDenseMatrix(int(args[0]), int(args[1]), list(args[2]))
        mod = sympy if hasattr(sympy, cls) else mexpr
        target = getattr(mod, cls, None)
        if target is None:
            from sympy.matrices.expressions.matexpr import MatrixElement

            target = {"MatrixElement": MatrixElement}.get(cls)
        if target is not None:
            return target(*args)
    if cls == "Order":
        # without re-evaluating
        return sympy.Expr.__new__(sympy.Order, *args)
    if cls == "Limit":
        return sympy.Limit(args[0], args[1], args[2], str(args[3]))
    if cls == "UnevaluatedExpr":
        return sympy.UnevaluatedExpr(args[0])
    raise NotImplementedError(f"cannot convert {kind} to sympy")
