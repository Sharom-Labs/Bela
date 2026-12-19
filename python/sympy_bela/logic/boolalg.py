"""``sympy.logic.boolalg``: Boolean algebra.

The core classes (``And``, ``Or``, ``Not``, ...) and normal forms live in
``sympy_bela.core``; this module adds ``Nand``, ``Nor``, ``Xnor``,
``Exclusive``, the algebraic normal form and the remaining helpers.
"""

from __future__ import annotations

import sys
from itertools import combinations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S, sympify  # noqa: F401 (SymPy's boolalg namespace)
from sympy_bela.core._boolalg import (  # noqa: F401 (SymPy's boolalg namespace)
    ITE,
    And,
    Boolean,
    BooleanAtom,
    BooleanFalse,
    BooleanFunction,
    BooleanTrue,
    Equivalent,
    Implies,
    Not,
    Or,
    POSform,
    SOPform,
    Xor,
    as_Boolean,
    bool_maxterm,
    bool_minterm,
    bool_monomial,
    conjuncts,
    disjuncts,
    distribute_and_over_or,
    distribute_or_over_and,
    eliminate_implications,
    is_cnf,
    is_dnf,
    is_literal,
    is_nnf,
    simplify_logic,
    to_cnf,
    to_dnf,
    to_nnf,
    truth_table,
)
from sympy_bela.core._registry import false, true  # noqa: F401 (SymPy's boolalg namespace)


class Nand(BooleanFunction):
    """Logical NAND: ``Nand(*args)`` evaluates to ``~And(*args)``."""

    __slots__ = ()


class Nor(BooleanFunction):
    """Logical NOR: ``Nor(*args)`` evaluates to ``~Or(*args)``."""

    __slots__ = ()


class Xnor(BooleanFunction):
    """Logical XNOR: ``Xnor(*args)`` evaluates to ``~Xor(*args)``."""

    __slots__ = ()


class Exclusive(BooleanFunction):
    """True if at most one argument is true: ``Exclusive(A, B, C)`` is
    ``~(A & B) & ~(A & C) & ~(B & C)``."""

    __slots__ = ()

    def __new__(cls, *args, evaluate=None, **options):
        args = [sympify(a) for a in args]
        return And(*[Not(And(a, b)) for a, b in combinations(args, 2)])


_r._register_more({c.__name__: c for c in (Nand, Nor, Xnor)})


to_int_repr = _r._native_function("to_int_repr", sys.modules[__name__])


term_to_integer = _r._native_function("term_to_integer", sys.modules[__name__])


def _find_predicates(expr):
    """The predicates (non-BooleanFunction parts) of ``expr``."""
    if not isinstance(expr, BooleanFunction):
        return {expr}
    return set().union(*(map(_find_predicates, expr.args)))


# -- algebraic normal form ----------------------------------------------------


to_anf = _r._native_function("to_anf", sys.modules[__name__])


is_anf = _r._native_function("is_anf", sys.modules[__name__])


distribute_xor_over_and = _r._native_function(
    "distribute_xor_over_and", sys.modules[__name__]
)


anf_coeffs = _r._native_function("anf_coeffs", sys.modules[__name__])


ANFform = _r._native_function("ANFform", sys.modules[__name__])


def _convert_to_varsANF(term, variables):
    temp = [variables[n] for n, t in enumerate(term) if t == 1]
    if not temp:
        return true
    return And(*temp)


def _ibin(i, n):
    return [int(b) for b in format(i, f"0{n}b")] if n else []


def _get_odd_parity_terms(n):
    return [e for e in [_ibin(i, n) for i in range(2**n)] if sum(e) % 2 == 1]


def _get_even_parity_terms(n):
    return [e for e in [_ibin(i, n) for i in range(2**n)] if sum(e) % 2 == 0]


# -- Quine-McCluskey helpers ---------------------------------------------------


def _check_pair(minterm1, minterm2):
    """The index of the one bit at which the two terms differ, else -1."""
    index = -1
    for x, i in enumerate(minterm1):
        if i != minterm2[x]:
            if index == -1:
                index = x
            else:
                return -1
    return index


def _convert_to_varsSOP(minterm, variables):
    temp = [
        variables[n] if val == 1 else Not(variables[n])
        for n, val in enumerate(minterm)
        if val != 3
    ]
    return And(*temp)


def _convert_to_varsPOS(maxterm, variables):
    temp = [
        variables[n] if val == 0 else Not(variables[n])
        for n, val in enumerate(maxterm)
        if val != 3
    ]
    return Or(*temp)


# -- bool_map and gates --------------------------------------------------------


bool_map = _r._native_function("bool_map", sys.modules[__name__])


BooleanGates = (And, Or, Xor, Nand, Nor, Not, Xnor, ITE)


gateinputcount = _r._native_function("gateinputcount", sys.modules[__name__])


# -- relational simplification patterns ----------------------------------------


def _simplify_patterns_and():
    """Two-term patterns for And: ``(Tuple(rel1, rel2), simplified)``."""
    return tuple(_r._simplify_patterns("and"))


def _simplify_patterns_and3():
    """Three-term patterns for And."""
    return tuple(_r._simplify_patterns("and3"))


def _simplify_patterns_or():
    """Two-term patterns for Or."""
    return tuple(_r._simplify_patterns("or"))


def _simplify_patterns_xor():
    """Two-term patterns for Xor."""
    return tuple(_r._simplify_patterns("xor"))


from sympy_bela.utilities.iterables import ibin

integer_to_term = ibin

for _l4class in (
    Nand,
    Nor,
    Xnor,
    Exclusive,
):
    _r._native_install(_l4class, _l4class.__name__)
del _l4class
simplify_univariate = _r._native_function("simplify_univariate", sys.modules[__name__])

for _speed_class in (And, Or, Not, Equivalent, Implies, BooleanAtom):
    _r._native_install(_speed_class, _speed_class.__name__)
del _speed_class
