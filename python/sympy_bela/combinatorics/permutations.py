"""Permutations and cycles (``sympy.combinatorics.permutations``).

``Permutation`` is an atom whose state (the array form and SymPy's caches)
lives in Rust (``bela_combinatorics::perm``); every method calls into
the bindings. ``Cycle`` is a dict, as in SymPy, whose entries the bindings
compute.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Atom, Expr
from sympy_bela.core.relational import _IS_EQ
from sympy_bela.core.sympify import _sympify
from sympy_bela.ntheory._util import as_int

__all__ = ["AppliedPermutation", "Cycle", "Perm", "Permutation"]

_perm_new = _r._native_function("comb_perm_new", sys.modules[__name__])
_perm_af_new = _r._native_function("comb_perm_af_new", sys.modules[__name__])
_perm_op = _r._native_function("comb_perm", sys.modules[__name__])
_perm_binary = _r._native_function("comb_perm2", sys.modules[__name__])
_af_op = _r._native_function("comb_af", sys.modules[__name__])
_af_power = _r._native_function("comb_af_pow", sys.modules[__name__])
_cycle_entries = _r._native_function("comb_cycle_entries", sys.modules[__name__])
_cycle_call = _r._native_function("comb_cycle_call", sys.modules[__name__])
_cycle_list = _r._native_function("comb_cycle_list", sys.modules[__name__])
_cycle_repr = _r._native_function("comb_cycle_repr", sys.modules[__name__])


def _af_rmul(a, b):
    """``[a[i] for i in b]``: ``b`` then ``a``."""
    return _af_op("rmul", list(a), list(b))


def _af_rmuln(*abc):
    """``abc[0][abc[1][...abc[-1][i]]]``."""
    return _af_op("rmuln", *[list(x) for x in abc])


def _af_parity(pi):
    """0 for an even array form, 1 for an odd one."""
    return _af_op("parity", list(pi))


def _af_invert(a):
    return _af_op("invert", list(a))


def _af_pow(a, n):
    return _af_power(list(a), int(n))


def _af_commutes_with(a, b):
    return _af_op("commutes_with", list(a), list(b))


class Cycle(dict):
    """A permutation as a dict from points to images, missing points
    fixed; ``Cycle(1, 2)(2, 3)`` composes left to right."""

    def __missing__(self, arg):
        return as_int(arg)

    def __iter__(self):
        yield from self.list()

    def __call__(self, *other):
        rv = Cycle()
        dict.update(rv, _cycle_call(self, other))
        return rv

    def __repr__(self):
        return _cycle_repr(self, False)

    def __str__(self):
        return _cycle_repr(self, True)

    def __init__(self, *args):
        dict.update(self, _cycle_entries(args))

    @property
    def size(self):
        return max(self.keys()) + 1 if self else 0


def _user_stacklevel():
    """The ``stacklevel`` of a warning raised from ``_perm_cyclic`` that
    points at the first caller outside bela."""
    import os
    import sys

    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    level, f = 3, sys._getframe(1).f_back
    while f is not None and os.path.abspath(f.f_code.co_filename).startswith(root):
        level += 1
        f = f.f_back
    return level


def _perm_cyclic(printer):
    """The printer's ``perm_cyclic``, or the deprecated class flag."""
    flag = Permutation.print_cyclic
    if flag is not None:
        from sympy_bela.utilities.exceptions import sympy_deprecation_warning

        sympy_deprecation_warning(
            f"""
                Setting Permutation.print_cyclic is deprecated. Instead use
                init_printing(perm_cyclic={flag}).
                """,
            deprecated_since_version="1.6",
            active_deprecations_target="deprecated-permutation-print_cyclic",
            stacklevel=_user_stacklevel(),
        )
        return flag
    return printer._settings.get("perm_cyclic", True)


class Permutation(Atom):
    """A permutation of ``0..n-1``, from an array form, cycles, a
    ``Cycle`` or another permutation (see SymPy's documentation)."""

    __slots__ = ("_p",)

    is_Permutation = True
    #: Deprecated: printing in cyclic form (use ``init_printing(perm_cyclic=)``).
    print_cyclic = None

    def __new__(cls, *args, size=None, **kwargs):
        return _perm_new(cls, args, size)

    @classmethod
    def _af_new(cls, perm):
        return _perm_af_new(cls, list(perm))

    def _q(self, op, arg=None):
        return _perm_op(self, op, arg)

    @property
    def args(self):
        return ()

    def __getnewargs__(self):
        return (self.array_form,)

    def __reduce__(self):
        return (type(self), (self.array_form,))

    def _hashable_content(self):
        return tuple(self.array_form)

    def __hash__(self):
        return self._q("hash")

    @property
    def _array_form(self):
        return self._q("array_form")

    @property
    def _cyclic_form(self):
        return self._q("_cyclic_form")

    @property
    def _rank(self):
        return self._q("_rank")

    @property
    def _size(self):
        return self._q("size")

    @property
    def array_form(self):
        return self._q("array_form")

    @property
    def cyclic_form(self):
        return self._q("cyclic_form")

    @property
    def full_cyclic_form(self):
        return self._q("full_cyclic_form")

    @property
    def size(self):
        return self._q("size")

    def __add__(self, other):
        return self._q("add", other)

    def __sub__(self, other):
        return self.__add__(-other)

    def __rmul__(self, other):
        return type(self)(other) * self

    def __mul__(self, other):
        from sympy_bela.combinatorics.perm_groups import Coset, PermutationGroup

        if isinstance(other, PermutationGroup):
            return Coset(self, other, dir="-")
        if not isinstance(other, Permutation):
            return NotImplemented
        return _perm_binary(self, "mul", other)

    def __pow__(self, n):
        if isinstance(n, Permutation):
            raise NotImplementedError(
                "p**p is not defined; do you mean p^p (conjugate)?"
            )
        return self._q("pow", int(n))

    def __rxor__(self, i):
        from sympy_bela.core.numbers import int_valued

        if int_valued(i):
            return self(i)
        raise NotImplementedError(f"i^p = p(i) when i is an integer, not {i}.")

    def __xor__(self, h):
        return _perm_binary(self, "xor", h)

    def __invert__(self):
        return self._q("invert")

    def __iter__(self):
        yield from self.array_form

    def __repr__(self):
        from sympy_bela.printing.repr import srepr

        return srepr(self)

    def __call__(self, *i):
        if len(i) == 1:
            i = i[0]
            if not hasattr(i, "__iter__"):
                return self._q("call", i)
            if len(i) != self.size:
                raise TypeError(f"{i} should have the length {self.size}.")
            af = self.array_form
            return [i[j] for j in af]
        return self * Permutation(Cycle(*i), size=self.size)

    @property
    def cardinality(self):
        return self._q("cardinality")

    @property
    def is_even(self):
        return not self.is_odd

    @property
    def is_odd(self):
        return bool(self.parity() % 2)

    @property
    def is_Singleton(self):
        return self.size == 1

    @property
    def is_Empty(self):
        return self.size == 0

    @property
    def is_identity(self):
        return self._q("is_identity")

    is_Identity = is_identity

    @property
    def cycle_structure(self):
        return self._q("cycle_structure")

    @property
    def cycles(self):
        return self._q("cycles")

    def _sympystr(self, printer):
        return self._q("str", _perm_cyclic(printer))

    def _sympyrepr(self, printer):
        return self._q("repr", _perm_cyclic(printer))


_r._native_install(Permutation, "Permutation")
_r._native_install(Cycle, "Cycle")

Perm = Permutation
_af_new = Perm._af_new


class AppliedPermutation(Expr):
    """A permutation applied to a symbolic variable."""

    def __new__(cls, perm, x, evaluate=None):
        if evaluate is None:
            evaluate = _r._get_evaluate()
        perm = _sympify(perm)
        x = _sympify(x)
        if not isinstance(perm, Permutation):
            raise ValueError(f"{perm} must be a Permutation instance.")  # noqa: TRY004
        if evaluate and x.is_Integer:
            return perm.apply(x)
        return Expr.__new__(cls, perm, x)


def _eval_is_eq(lhs, rhs):
    """``Eq`` of two permutations: decided when they have one size."""
    if lhs.size != rhs.size:
        return None
    return lhs.array_form == rhs.array_form


# Group algorithms are initialized separately, only when a group is used.
_r._comb_init_perm(Permutation, Cycle)
_r._comb_init_applied(AppliedPermutation)

_IS_EQ[(Permutation, Permutation)] = _eval_is_eq
