"""Free groups (``sympy.combinatorics.free_groups``).

A ``FreeGroupElement`` is, as in SymPy, a tuple of ``(symbol, exponent)``
syllables; the word algorithms run in Rust
(``bela_combinatorics::free_groups``) on generator indices.
"""

from __future__ import annotations

import sys
from typing import ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.core import (
    Expr,
    S,
    Symbol,  # noqa: F401 - runtime factory's nominal type metadata
)
from sympy_bela.core import symbols as _symbols
from sympy_bela.core.sympify import CantSympify
from sympy_bela.ntheory._util import as_int
from sympy_bela.printing.defaults import DefaultPrinting
from sympy_bela.utilities.iterables import iterable
from sympy_bela.utilities.magic import pollute  # noqa: F401 -- live source binding

__all__ = ["free_group", "vfree_group", "xfree_group"]

_native_fg_word = _r._native_function("fg_word", sys.modules[__name__])


vfree_group = _r._native_function("vfree_group", sys.modules[__name__])


def _parse_symbols(symbols):
    if not symbols:
        return ()
    if isinstance(symbols, str):
        return _symbols(symbols, seq=True)
    if isinstance(symbols, (Expr, FreeGroupElement)):
        return (symbols,)
    if is_sequence(symbols):
        if all(isinstance(s, str) for s in symbols):
            return _symbols(symbols)
        if all(isinstance(s, Expr) for s in symbols):
            return symbols
    raise ValueError(
        "The type of `symbols` must be one of the following: "
        "a str, Symbol/Expr or a sequence of "
        "one of these types"
    )


def is_sequence(i):
    return hasattr(i, "__getitem__") and iterable(i)


_free_group_cache: dict[int, FreeGroup] = {}


class FreeGroup(DefaultPrinting):
    """The free group on a tuple of symbols (cached: equal symbols give
    the same group)."""

    is_associative = True
    is_group = True
    is_FreeGroup = True
    is_PermutationGroup = False
    relators: ClassVar[list] = []

    def __getnewargs__(self):
        return (self.symbols,)

    def __getstate__(self):
        return None

    def _generators(self):
        return _r._free_group_generators(self)

    def clone(self, symbols=None):
        return self.__class__(symbols or self.symbols)

    def __contains__(self, i):
        if not isinstance(i, FreeGroupElement):
            return False
        return self == i.group

    def __hash__(self):
        return self._hash

    def __len__(self):
        return self.rank

    def __str__(self):
        if self.rank > 30:
            return f"<free group with {self.rank} generators>"
        return f"<free group on the generators {self.generators}>"

    __repr__ = __str__

    def __getitem__(self, index):
        return self.clone(symbols=self.symbols[index])

    def __eq__(self, other):
        return self is other

    def index(self, gen):
        if isinstance(gen, self.dtype):
            return self.generators.index(gen)
        raise ValueError(f"expected a generator of Free Group {self}, got {gen}")

    def order(self):
        return S.One if self.rank == 0 else S.Infinity

    @property
    def elements(self):
        if self.rank == 0:
            return {self.identity}
        raise ValueError(
            "Group contains infinitely many elements, hence cannot be represented"
        )

    @property
    def rank(self):
        return self._rank

    @property
    def is_abelian(self):
        return self.rank in (0, 1)

    @property
    def identity(self):
        return self.dtype()

    def contains(self, g):
        if not isinstance(g, FreeGroupElement):
            return False
        return self == g.group

    def center(self):
        return {self.identity}

    # -- conversion of words to and from the bindings' form ------------------

    def _word(self, w):
        return _r._free_group_word(self, w)

    def _elem(self, w):
        syms = self.symbols
        return self.dtype(tuple((syms[i], e) for i, e in w))


def _same(group, other, what="be multiplied"):
    if not isinstance(other, group.dtype):
        raise TypeError(f"only FreeGroup elements of same FreeGroup can {what}")


class FreeGroupElement(CantSympify, DefaultPrinting, tuple):
    """A word of a free group: a tuple of ``(symbol, exponent)``."""

    __slots__ = ()
    is_assoc_word = True
    _hash = None

    def _w(self):
        return self.group._word(self)

    def _op(self, op, *args):
        return _native_fg_word(op, self._w(), *args)

    def _e(self, w):
        return self.group._elem(w)

    def __hash__(self):
        _hash = self._hash
        if _hash is None:
            self._hash = _hash = hash((self.group, tuple(self)))
        return _hash

    def copy(self):
        return self.new(self)

    @property
    def is_identity(self):
        return not self.array_form

    @property
    def array_form(self):
        return tuple(self)

    @property
    def letter_form(self):
        syms = self.group.symbols
        return tuple(
            syms[l - 1] if l > 0 else -syms[-l - 1] for l in self._op("letters")
        )

    def __getitem__(self, i):
        return self._e(self._op("getitem", i))

    def index(self, gen):
        return self._op("index", gen._w())

    @property
    def letter_form_elm(self):
        return [self._e(self._op("getitem", i)) for i in range(len(self))]

    @property
    def ext_rep(self):
        return tuple(x for syl in self.array_form for x in syl)

    def __contains__(self, gen):
        return gen.array_form[0][0] in tuple(r[0] for r in self.array_form)

    def __str__(self):
        if self.is_identity:
            return "<identity>"
        parts = [str(s) if e == 1 else f"{s}**{e}" for s, e in self.array_form]
        return "*".join(parts)

    __repr__ = __str__

    def __pow__(self, n):
        return self._e(self._op("pow", as_int(n)))

    def __mul__(self, other):
        _same(self.group, other)
        if self.is_identity:
            return other
        if other.is_identity:
            return self
        return self._e(self._op("mul", other._w()))

    def __truediv__(self, other):
        _same(self.group, other)
        return self * other.inverse()

    def __rtruediv__(self, other):
        _same(self.group, other)
        return other * self.inverse()

    def __add__(self, other):
        return NotImplemented

    def inverse(self):
        return self._e(self._op("inverse"))

    def order(self):
        return S.One if self.is_identity else S.Infinity

    def commutator(self, other):
        if not isinstance(other, self.group.dtype):
            raise ValueError(  # noqa: TRY004  (as SymPy)
                "commutator of only FreeGroupElement of the same FreeGroup exists"
            )
        return self.inverse() * other.inverse() * self * other

    def eliminate_words(self, words, _all=False, inverse=True):
        if isinstance(words, dict):
            pairs = [(k._w(), v._w()) for k, v in words.items()]
        else:
            pairs = [(k._w(), None) for k in words]
        return self._e(self._op("eliminate_words", pairs, _all, inverse))

    def eliminate_word(self, gen, by=None, _all=False, inverse=True):
        by = None if by is None else by._w()
        return self._e(self._op("eliminate_word", gen._w(), by, _all, inverse))

    def __len__(self):
        return sum(abs(j) for (i, j) in tuple.__iter__(self))

    def __eq__(self, other):
        if not isinstance(other, self.group.dtype):
            return False
        return tuple.__eq__(self, other)

    def __ne__(self, other):
        return not self == other

    def __lt__(self, other):
        _same(self.group, other, "be compared")
        return self._op("lt", other._w())

    def __le__(self, other):
        return self == other or self < other

    def __gt__(self, other):
        _same(self.group, other, "be compared")
        return not self <= other

    def __ge__(self, other):
        return not self < other

    def exponent_sum(self, gen):
        return self._op("exponent_sum", gen._w())

    def generator_count(self, gen):
        return self._op("generator_count", gen._w())

    def subword(self, from_i, to_j, strict=True):
        return self._e(self._op("subword", from_i, to_j, strict))

    def subword_index(self, word, start=0):
        return self._op("subword_index", word._w(), start)

    def is_dependent(self, word):
        return self._op("is_dependent", word._w())

    def is_independent(self, word):
        return not self.is_dependent(word)

    def contains_generators(self):
        gens = self.group.generators
        return {gens[i] for i in self._op("contains_generators")}

    def cyclic_subword(self, from_i, to_j):
        return self._e(self._op("cyclic_subword", from_i, to_j))

    def cyclic_conjugates(self):
        return {self._e(w) for w in self._op("cyclic_conjugates")}

    def is_cyclic_conjugate(self, w):
        return self._op("is_cyclic_conjugate", w._w())

    def number_syllables(self):
        return len(self.array_form)

    def exponent_syllable(self, i):
        return self.array_form[i][1]

    def generator_syllable(self, i):
        return self.array_form[i][0]

    def sub_syllables(self, from_i, to_j):
        if not isinstance(from_i, int) or not isinstance(to_j, int):
            raise ValueError("both arguments should be integers")  # noqa: TRY004
        return self._e(self._op("sub_syllables", from_i, to_j))

    def substituted_word(self, from_i, to_j, by):
        return self._e(self._op("substituted_word", from_i, to_j, by._w()))

    def is_cyclically_reduced(self):
        return self._op("is_cyclically_reduced")

    def identity_cyclic_reduction(self):
        return self._e(self._op("identity_cyclic_reduction"))

    def cyclic_reduction(self, removed=False):
        word, g = self._op("cyclic_reduction")
        word, g = self._e(word), self._e(g)
        return (word, g) if removed else word

    def power_of(self, other):
        return self._op("power_of", other._w())


# Both public constructors and the class constructor enter the same table.
_r._free_group_init(FreeGroup)
_r._native_install(FreeGroup, "FreeGroup")
free_group = _r._native_function("free_group", sys.modules[__name__])
xfree_group = _r._native_function("xfree_group", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(FreeGroupElement, "FreeGroupElement")
