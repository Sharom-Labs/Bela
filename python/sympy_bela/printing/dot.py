"""SymPy's ``sympy.printing.dot``: the DOT (Graphviz) description of an
expression tree. The functions are Rust
(``crates/bela-py/src/printing/dot.rs``); this is their signatures."""

import sys as _sys

import sympy_bela._sympy_bela as _r

_dot_purestr = _r._native_function("slim_pr3_dot_purestr", _sys.modules[__name__])
_dot_styleof = _r._native_function("slim_pr3_dot_styleof", _sys.modules[__name__])
_dot_attrprint = _r._native_function("slim_pr3_dot_attrprint", _sys.modules[__name__])
_dot_node = _r._native_function("slim_pr3_dot_node", _sys.modules[__name__])
_dot_edges = _r._native_function("slim_pr3_dot_edges", _sys.modules[__name__])
_dot_print = _r._native_function("slim_pr3_dot_print", _sys.modules[__name__])
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import Expr
from sympy_bela.core.numbers import Float, Integer, Rational
from sympy_bela.core.symbol import Symbol

__all__ = ["dotprint"]

default_styles = (
    (Basic, {"color": "blue", "shape": "ellipse"}),
    (Expr, {"color": "black"}),
)

slotClasses = (Symbol, Integer, Rational, Float)

template = """digraph{

# Graph style
%(graphstyle)s

#########
# Nodes #
#########

%(nodes)s

#########
# Edges #
#########

%(edges)s
}"""

_graphstyle = {"rankdir": "TD", "ordering": "out"}


def _not_basic(x):
    return not isinstance(x, Basic)


def purestr(x, with_args=False):
    """A string that follows ``obj = type(obj)(*obj.args)`` exactly; with
    ``with_args``, also those of the arguments."""
    return _dot_purestr(x, with_args)


def styleof(expr, styles=default_styles):
    """Merge style dictionaries in order"""
    return _dot_styleof(expr, styles)


def attrprint(d, delimiter=", "):
    """Print a dictionary of attributes"""
    return _dot_attrprint(d, delimiter)


def dotnode(expr, styles=default_styles, labelfunc=str, pos=(), repeat=True):
    """String defining a node"""
    return _dot_node(expr, styles, labelfunc, pos, repeat)


def dotedges(expr, atom=_not_basic, pos=(), repeat=True):
    """List of strings for all expr->expr.arg pairs"""
    return _dot_edges(expr, atom, pos, repeat)


def dotprint(
    expr,
    styles=default_styles,
    atom=_not_basic,
    maxdepth=None,
    repeat=True,
    labelfunc=str,
    **kwargs,
):
    """DOT description of a SymPy expression tree"""
    graphstyle = _graphstyle.copy()
    graphstyle.update(kwargs)
    return _dot_print(expr, styles, atom, maxdepth, repeat, labelfunc, graphstyle)
