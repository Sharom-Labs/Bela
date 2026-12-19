"""SymPy's ``sympy.functions.combinatorial``: the factorials and binomial
coefficients of ``factorials`` and the number sequences of ``numbers``."""

from sympy_bela.functions.combinatorial import factorials, numbers

# SymPy's package binds only its modules (each name is in its module).
__all__ = [
    "factorials",
    "numbers",
]
