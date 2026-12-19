"""Engine inspection, parallelism controls and compiled programs."""

from sympy_bela._sympy_bela import Expression as _Expression
from sympy_bela._sympy_bela import Program, live_nodes
from sympy_bela._sympy_bela import node_stats as _node_stats
from sympy_bela._parallel import get_num_threads, set_num_threads
from sympy_bela.core.expr import Expr as _DialectExpr

__all__ = ["Program", "get_num_threads", "live_nodes", "set_num_threads", "stats"]


def stats(exprs) -> dict:
    """Count DAG and tree nodes and operations in one or more expressions.

    An n-ary sum or product counts as n-1 operations. The DAG counts each
    distinct subexpression once; the tree counts each occurrence.
    """
    if isinstance(exprs, (_Expression, _DialectExpr)):
        exprs = [exprs]
    return _node_stats(list(exprs))
