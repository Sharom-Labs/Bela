"""SymPy's sets over bela: ``Interval``, ``FiniteSet``, ``Union``,
``Intersection``, ``Complement``, ``SymmetricDifference``, ``ProductSet``,
``Range``, the singleton sets (``S.Reals``, ``S.Integers``, ...) and
``Contains``.

The classes are thin: construction, evaluation and the set operations run
in Rust (``bela_sets``), ported from ``sympy/sets``.
"""

from __future__ import annotations

import itertools as _itertools
import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.basic as _b

_sv1_set_expr = _r._native_function("slim_sv1_set_expr")
_sv1_set_bool = _r._native_function("slim_sv1_set_bool")
_sv1_range_slice = _r._native_function("slim_sv1_range_slice")
from sympy_bela import core as _core
from sympy_bela.core import Basic, Expr, S, sympify
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.core.function import _func_name
from sympy_bela.core.operations import LatticeOp
from sympy_bela.core.singleton import _SINGLETON_CLASSES
from sympy_bela.core.sympify import _iterable, _sympify

__all__ = [
    "Complement",
    "ComplexRegion",
    "ConditionSet",
    "Contains",
    "DisjointUnion",
    "EmptySet",
    "FiniteSet",
    "ImageSet",
    "Integers",
    "Intersection",
    "Interval",
    "Naturals",
    "Naturals0",
    "OmegaPower",
    "Ordinal",
    "PowerSet",
    "ProductSet",
    "Range",
    "Rationals",
    "Reals",
    "Set",
    "SymmetricDifference",
    "Union",
    "UniversalSet",
    "imageset",
    "ord0",
]


def _evaluating(evaluate):
    return _r._get_evaluate() if evaluate is None else bool(evaluate)


def _as_set_operand(other):
    """``other`` sympified if it is a Set, else None (``sympify_return``)."""
    try:
        other = sympify(other, strict=True)
    except _core.SympifyError:
        return None
    return other if isinstance(other, Set) else None


def _warn_is_EmptySet():
    from sympy_bela.utilities.exceptions import sympy_deprecation_warning

    sympy_deprecation_warning(
        """
        The is_EmptySet attribute of Set objects is deprecated.
        Use 's is S.EmptySet" or 's.is_empty' instead.
        """,
        deprecated_since_version="1.5",
        active_deprecations_target="deprecated-is-emptyset",
        stacklevel=4,
    )


def _rebuild_set(name, args):
    return _r._set_new(name, list(args), evaluate=False)


class Set(Basic, EvalfMixin):
    """The base class of sets, as SymPy's ``Set``."""

    __slots__ = ()
    is_number = False
    is_iterable = False
    is_interval = False
    is_FiniteSet = False
    is_Interval = False
    is_ProductSet = False
    is_Union = False
    is_Intersection = None
    is_UniversalSet = None
    is_Complement = None
    is_ComplexRegion = False
    is_SymmetricDifference = None
    is_comparable = False

    def __new__(cls, *args):
        if cls is not Set:
            return Basic.__new__(cls, *args)
        return _r._set_new("Set", [sympify(a) for a in args])

    @property
    def is_EmptySet(self):
        """Deprecated: use ``s is S.EmptySet`` or ``s.is_empty``."""
        _warn_is_EmptySet()

    def __reduce__(self):
        if _b.is_user(self):
            return Basic.__reduce__(self)
        return (_rebuild_set, (type(self).__name__, self.args))

    @staticmethod
    def _infimum_key(expr):
        """The sort key of ``expr.inf`` (``oo`` when it has none or it is
        not comparable), for sorting sets by their infimum."""
        try:
            infimum = expr.inf
            assert infimum.is_comparable
            infimum = infimum.evalf()
        except (NotImplementedError, AttributeError, AssertionError, ValueError):
            from sympy_bela.core import S

            infimum = S.Infinity
        return infimum

    # SymPy's Reals equals (and hashes as) Interval(-oo, oo), also inside
    # other sets.
    def __eq__(self, other):
        if isinstance(other, _r.Base):
            return _r.Base.__eq__(_r._set_normal(self), _r._set_normal(other))
        return _r.Base.__eq__(self, other)

    def __ne__(self, other):
        eq = self.__eq__(other)
        return eq if eq is NotImplemented else not eq

    def __hash__(self):
        return _r.Base.__hash__(_r._set_normal(self))

    def _contains(self, other):
        """``True``-like Boolean, ``false``, a condition, or None when
        membership is unknown."""
        return _r._set_contains_raw(self, sympify(other))

    # -- operations --------------------------------------------------------

    def as_relational(self, symbol):
        """The condition for ``symbol`` to be in the set."""
        return _sv1_set_expr("as_relational", self, sympify(symbol))

    # -- properties ----------------------------------------------------------

    @property
    def inf(self):
        return _sv1_set_expr("inf", self)

    @property
    def sup(self):
        return _sv1_set_expr("sup", self)

    @property
    def measure(self):
        return _sv1_set_expr("measure", self)

    @property
    def boundary(self):
        return _sv1_set_expr("boundary", self)

    @property
    def closure(self):
        return _sv1_set_expr("closure", self)

    @property
    def interior(self):
        return _sv1_set_expr("interior", self)

    @property
    def is_open(self):
        return _sv1_set_bool("is_open", self)

    @property
    def is_closed(self):
        return _sv1_set_bool("is_closed", self)

    @property
    def is_empty(self):
        return _sv1_set_bool("is_empty", self)

    @property
    def is_finite_set(self):
        return _sv1_set_bool("is_finite_set", self)

    def evalf(
        self,
        n=15,
        subs=None,
        maxn=100,
        chop=False,
        strict=False,
        quad=None,
        verbose=False,
    ):
        """``EvalfMixin.evalf``: a set evaluates through ``_eval_evalf``
        (after ``subs``, if given)."""
        prec = _r._dps_to_prec(15 if n is None else n)
        return (self if subs is None else self.subs(subs))._eval_evalf(prec)

    n = evalf

    def _eval_evalf(self, prec):
        dps = _r._prec_to_dps(prec)
        return self.func(*[arg.evalf(n=dps) for arg in self.args])

    def simplify(self, **kwargs):
        """See the simplify function in sympy.simplify"""
        from sympy_bela._sympy_bela.simplify import simplify

        return simplify(self, **kwargs)

    # -- operators -----------------------------------------------------------

    def __add__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else self.union(other)

    def __or__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else self.union(other)

    def __and__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else self.intersect(other)

    def __mul__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else ProductSet(self, other)

    def __xor__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else SymmetricDifference(self, other)

    def __sub__(self, other):
        other = _as_set_operand(other)
        return NotImplemented if other is None else Complement(self, other)

    def __pow__(self, exp, mod=None):
        try:
            exp = sympify(exp, strict=True)
        except _core.SympifyError:
            return NotImplemented
        if not isinstance(exp, Expr):
            return NotImplemented
        if not (exp.is_Integer and exp >= 0):
            raise ValueError(f"{exp}: Exponent must be a positive Integer")
        return ProductSet(*[self] * int(exp))

    def _no_op(self, *args):
        return NotImplemented

    __radd__ = __rsub__ = __rmul__ = __rtruediv__ = __truediv__ = _no_op
    __rpow__ = __mod__ = __rmod__ = __floordiv__ = __rfloordiv__ = _no_op
    __ror__ = __rand__ = __rxor__ = _no_op

    def __neg__(self):
        raise TypeError(f"bad operand type for unary -: '{type(self).__name__}'")

    def __pos__(self):
        raise TypeError(f"bad operand type for unary +: '{type(self).__name__}'")

    def __abs__(self):
        raise TypeError(f"bad operand type for abs(): '{type(self).__name__}'")

    def __contains__(self, other):
        other = _sympify(other)
        return _sv1_set_bool("in", self, other)


# -- the singletons ------------------------------------------------------------


class EmptySet(Set):
    """The empty set, ``S.EmptySet``."""

    __slots__ = ()
    is_FiniteSet = True

    def __new__(cls):
        return _r._set_singleton("EmptySet")

    def __reduce__(self):
        return (type(self), ())

    @property
    def is_EmptySet(self):
        _warn_is_EmptySet()
        return True

    def __len__(self):
        return 0

    def __iter__(self):
        return iter([])

    @property
    def measure(self):
        return 0


class UniversalSet(Set):
    """The universal set, ``S.UniversalSet``."""

    __slots__ = ()
    is_UniversalSet = True

    def __new__(cls):
        return _r._set_singleton("UniversalSet")

    def __reduce__(self):
        return (type(self), ())


class Naturals(Set):
    """The natural numbers 1, 2, 3, ..., ``S.Naturals``."""

    __slots__ = ()
    is_iterable = True

    def __new__(cls):
        return _r._set_singleton(cls.__name__)

    def __reduce__(self):
        return (type(self), ())

    def __iter__(self):
        i = self.inf
        while True:
            yield i
            i = i + 1


class Naturals0(Naturals):
    """The nonnegative integers 0, 1, 2, ..., ``S.Naturals0``."""

    __slots__ = ()


class Integers(Set):
    """The integers, ``S.Integers``."""

    __slots__ = ()
    is_iterable = True

    def __new__(cls):
        return _r._set_singleton("Integers")

    def __reduce__(self):
        return (type(self), ())

    def __iter__(self):
        yield S.Zero
        i = S.One
        while True:
            yield i
            yield -i
            i = i + 1


class Rationals(Set):
    """The rational numbers, ``S.Rationals``."""

    __slots__ = ()
    is_iterable = True

    def __new__(cls):
        return _r._set_singleton("Rationals")

    def __reduce__(self):
        return (type(self), ())

    def __iter__(self):
        from math import gcd

        yield S.Zero
        yield S.One
        yield S.NegativeOne
        d = 2
        while True:
            for n in range(d):
                if gcd(n, d) == 1:
                    yield _core.Rational(n, d)
                    yield _core.Rational(d, n)
                    yield _core.Rational(-n, d)
                    yield _core.Rational(-d, n)
            d += 1


# -- intervals -----------------------------------------------------------------


class Interval(Set):
    """A real interval: ``Interval(start, end, left_open=False,
    right_open=False)``."""

    __slots__ = ()
    is_Interval = True

    @property
    def start(self):
        return self.args[0]

    @property
    def end(self):
        return self.args[1]

    @property
    def left_open(self):
        return self.args[2]

    @property
    def right_open(self):
        return self.args[3]

    @property
    def left(self):
        return self.start

    @property
    def right(self):
        return self.end

    @property
    def is_left_unbounded(self):
        return self.left is S.NegativeInfinity or self.left == _core.Float("-inf")

    @property
    def is_right_unbounded(self):
        return self.right is S.Infinity or self.right == _core.Float("+inf")

    def _is_comparable(self, other):
        return all(
            p.is_comparable for p in (self.start, self.end, other.start, other.end)
        )

    def _eval_evalf(self, prec):
        return Interval(
            self.left._evalf(prec),
            self.right._evalf(prec),
            left_open=self.left_open,
            right_open=self.right_open,
        )

    def to_mpi(self, prec=53):
        import mpmath

        def mpf(e):
            v = e.evalf(_r._prec_to_dps(prec))
            return mpmath.mpf(v._mpf_) if v.is_Float else mpmath.mpf(float(v))

        return mpmath.mpi(mpf(self.start), mpf(self.end))


# `open`, `Lopen`, `Ropen` (the shared native operations).
_r._native_install(Interval, "Interval")


class Reals(Interval):
    """The real line, ``S.Reals``: equal to ``Interval(-oo, oo)``."""

    __slots__ = ()

    def __new__(cls):
        return _r._set_singleton("Reals")

    def __reduce__(self):
        return (type(self), ())

    @property
    def start(self):
        return S.NegativeInfinity

    @property
    def end(self):
        return S.Infinity

    @property
    def left_open(self):
        return True

    @property
    def right_open(self):
        return True

    def __eq__(self, other):
        return other == Interval(S.NegativeInfinity, S.Infinity)

    def __ne__(self, other):
        return not self == other

    def __hash__(self):
        return hash(Interval(S.NegativeInfinity, S.Infinity))


# -- finite sets -----------------------------------------------------------------


class FiniteSet(Set):
    """A finite set of elements: ``FiniteSet(1, 2, x)``."""

    __slots__ = ("_args_set",)
    is_FiniteSet = True
    is_iterable = True

    def __new__(cls, *args, **kwargs):
        args = [sympify(a) for a in args]
        evaluate = _evaluating(kwargs.get("evaluate"))
        result = _r._set_new("FiniteSet", args, evaluate=evaluate)
        if cls is not FiniteSet and type(result) is FiniteSet:
            result = Basic.__new__(cls, *result.args)
        return result

    @property
    def _elements(self):
        return frozenset(self.args)

    def __iter__(self):
        return iter(self.args)

    def __len__(self):
        return len(self.args)

    @property
    def measure(self):
        return 0

    @property
    def _sorted_args(self):
        return self.args

    def _check(self, other):
        if not isinstance(other, Set):
            raise TypeError(f"Invalid comparison of set with {_func_name(other)}")

    def __ge__(self, other):
        self._check(other)
        return other.is_subset(self)

    def __gt__(self, other):
        self._check(other)
        return self.is_proper_superset(other)

    def __le__(self, other):
        self._check(other)
        return self.is_subset(other)

    def __lt__(self, other):
        self._check(other)
        return self.is_proper_subset(other)

    def __eq__(self, other):
        if isinstance(other, (set, frozenset)):
            return self._args_set == other
        return Set.__eq__(self, other)

    def __ne__(self, other):
        return not self == other

    __hash__ = Set.__hash__

    def _eval_evalf(self, prec):
        dps = _r._prec_to_dps(prec)
        return FiniteSet(*[elem.evalf(n=dps) for elem in self])

    def simplify(self, **kwargs):
        from sympy_bela._sympy_bela.simplify import simplify

        return FiniteSet(*[simplify(e, **kwargs) for e in self])


def _args_set_on_demand(slot):
    """``slot``, filled when it is first read: making the set of a deep
    object at once would hash everything in it."""

    def get(self):
        try:
            return slot.__get__(self)
        except AttributeError:
            slot.__set__(self, set(self.args))
            return slot.__get__(self)

    return property(get, slot.__set__, slot.__delete__)


FiniteSet._args_set = _args_set_on_demand(FiniteSet._args_set)


# -- set operations --------------------------------------------------------------


class Union(Set, LatticeOp):
    """The union of sets: ``Union(a, b)``, ``a | b``."""

    __slots__ = ()
    is_Union = True

    def __new__(cls, *args, **kwargs):
        args = [_sympify(a) for a in args]
        evaluate = _evaluating(kwargs.get("evaluate"))
        return _r._set_new("Union", args, evaluate=evaluate)

    @property
    def _argset(self):
        return frozenset(self.args)

    @property
    def identity(self):
        return S.EmptySet

    @property
    def zero(self):
        return S.UniversalSet

    @property
    def is_iterable(self):
        return all(arg.is_iterable for arg in self.args)

    def __iter__(self):
        return _roundrobin(*(iter(a) for a in self.args))


def _iproduct(*iterables):
    """``sympy.utilities.iterables.iproduct``: the Cartesian product of
    possibly infinite iterables, in breadth-first order."""
    if len(iterables) == 0:
        yield ()
        return
    if len(iterables) == 1:
        for e in iterables[0]:
            yield (e,)
    elif len(iterables) == 2:
        yield from _iproduct2(*iterables)
    else:
        first, others = iterables[0], iterables[1:]
        for ef, eo in _iproduct2(first, _iproduct(*others)):
            yield (ef, *eo)


def _iproduct2(iterable1, iterable2):
    it1, it2 = iter(iterable1), iter(iterable2)
    elems1, elems2 = [], []
    sentinel = object()

    def append(it, elems):
        e = next(it, sentinel)
        if e is not sentinel:
            elems.append(e)

    n = 0
    append(it1, elems1)
    append(it2, elems2)
    while n <= len(elems1) + len(elems2):
        for m in range(n - len(elems1) + 1, len(elems2)):
            yield (elems1[n - m], elems2[m])
        n += 1
        append(it1, elems1)
        append(it2, elems2)


def _roundrobin(*iterables):
    """``sympy.utilities.iterables.roundrobin``."""
    nexts = _itertools.cycle(iter(it).__next__ for it in iterables)
    pending = len(iterables)
    while pending:
        try:
            for nxt in nexts:
                yield nxt()
        except StopIteration:
            pending -= 1
            nexts = _itertools.cycle(_itertools.islice(nexts, pending))


class Intersection(Set, LatticeOp):
    """The intersection of sets: ``Intersection(a, b)``, ``a & b``."""

    __slots__ = ()
    is_Intersection = True

    def __new__(cls, *args, evaluate=None):
        args = [_sympify(a) for a in args]
        return _r._set_new("Intersection", args, evaluate=_evaluating(evaluate))

    @property
    def _argset(self):
        return frozenset(self.args)

    @property
    def identity(self):
        return S.UniversalSet

    @property
    def zero(self):
        return S.EmptySet

    @property
    def is_iterable(self):
        return any(arg.is_iterable for arg in self.args)

    def __iter__(self):
        candidates = [a for a in self.args if a.is_iterable] + [
            a for a in self.args if a.is_iterable is None
        ]
        finite_candidates, others = [], []
        for candidate in candidates:
            try:
                len(candidate)
            except TypeError:
                others.append(candidate)
            else:
                finite_candidates.append(candidate)
        finite_candidates.sort(key=len)
        completed = False
        for s in finite_candidates + others:
            other = Intersection(*[a for a in self.args if a != s], evaluate=False)
            completed = True
            for x in s:
                try:
                    if x in other:
                        yield x
                except TypeError:
                    completed = False
            if completed:
                return
        if not completed:
            if not candidates:
                raise TypeError("None of the constituent sets are iterable")
            raise TypeError(
                "The computation had not completed because of the "
                "undecidable set membership is found in every candidates."
            )

    @staticmethod
    def _handle_finite_sets(args):
        return _r._handle_finite_sets([_sympify(a) for a in args])


class Complement(Set):
    """``Complement(a, b)``: the elements of ``a`` not in ``b``, ``a - b``."""

    __slots__ = ()
    is_Complement = True

    def __new__(cls, a, b, evaluate=True):
        a, b = _sympify(a), _sympify(b)
        return _r._set_new("Complement", [a, b], evaluate=bool(evaluate))

    @property
    def is_iterable(self):
        if self.args[0].is_iterable:
            return True
        return None

    def __iter__(self):
        a, b = self.args
        for x in a:
            if x not in b:
                yield x


class SymmetricDifference(Set):
    """``SymmetricDifference(a, b)``: the elements in exactly one of them,
    ``a ^ b``."""

    __slots__ = ()
    is_SymmetricDifference = True

    def __new__(cls, a, b, evaluate=True):
        a, b = sympify(a), sympify(b)
        return _r._set_new("SymmetricDifference", [a, b], evaluate=bool(evaluate))

    @property
    def is_iterable(self):
        if all(arg.is_iterable for arg in self.args):
            return True
        return None

    def __iter__(self):
        args = self.args
        for item in _roundrobin(*(iter(arg) for arg in args)):
            count = sum(1 for s in args if item in s)
            if count % 2 == 1:
                yield item


class ProductSet(Set):
    """The Cartesian product of sets: ``ProductSet(a, b)``, ``a * b``."""

    __slots__ = ()
    is_ProductSet = True

    def __new__(cls, *sets, **assumptions):
        if assumptions:
            raise NotImplementedError("ProductSet with assumptions")
        if (
            len(sets) == 1
            and _iterable(sets[0])
            and not isinstance(sets[0], (Set, set))
        ):
            from sympy_bela.utilities.exceptions import sympy_deprecation_warning

            sympy_deprecation_warning(
                """
ProductSet(iterable) is deprecated. Use ProductSet(*iterable) instead.
                """,
                deprecated_since_version="1.5",
                active_deprecations_target="deprecated-productset-iterable",
            )
            sets = tuple(sets[0])
        sets = [sympify(s) for s in sets]
        if not all(isinstance(s, Set) for s in sets):
            raise TypeError("Arguments to ProductSet should be of type Set")
        return _r._set_new("ProductSet", sets)

    @property
    def sets(self):
        return self.args

    @property
    def is_iterable(self):
        return all(s.is_iterable for s in self.sets)

    def __iter__(self):
        return _iproduct(*self.sets)

    @property
    def measure(self):
        # As SymPy multiplies them: Python ints stay ints (FiniteSet.measure
        # is the int 0).
        measure = 1
        for s in self.sets:
            measure *= s.measure
        return measure

    def __len__(self):
        n = 1
        for s in self.args:
            n *= len(s)
        return n

    def __bool__(self):
        return all(self.sets)


# -- Range -----------------------------------------------------------------------


class Range(Set):
    """A range of integers: ``Range(stop)``, ``Range(start, stop, step=1)``."""

    __slots__ = ()

    def __new__(cls, *args):
        if len(args) == 1 and isinstance(args[0], range):
            raise TypeError(f"use sympify({args[0]}) to convert range to Range")
        slc = slice(*args)
        if slc.step == 0:
            raise ValueError("step cannot be 0")
        start, stop, step = slc.start or 0, slc.stop, slc.step or 1
        try:
            start, stop, step = (sympify(w) for w in (start, stop, step))
        except _core.SympifyError:
            raise ValueError(
                "\nFinite arguments to Range must be integers; `imageset` can define\n"
                "other cases, e.g. use `imageset(i, i/10, Range(3))` to give [0, 1/10,\n"
                "1/5]."
            ) from None
        return _r._set_new("Range", [start, stop, step])

    start = property(lambda self: self.args[0])
    stop = property(lambda self: self.args[1])
    step = property(lambda self: self.args[2])

    @property
    def reversed(self):
        return _sv1_set_expr("reversed", self)

    @property
    def size(self):
        return _sv1_set_expr("size", self)

    @property
    def is_iterable(self):
        dif = self.stop - self.start
        n = dif / self.step
        if not (n.has(S.Infinity) or n.has(S.NegativeInfinity) or n.is_Integer):
            return False
        if self.start in [S.NegativeInfinity, S.Infinity]:
            return False
        return bool(n.is_extended_nonnegative and all(i.is_integer for i in self.args))

    def __iter__(self):
        n = self.size
        if not (n.has(S.Infinity) or n.has(S.NegativeInfinity) or n.is_Integer):
            raise TypeError("Cannot iterate over symbolic Range")
        if self.start in [S.NegativeInfinity, S.Infinity]:
            raise TypeError("Cannot iterate over Range with infinite start")
        if self.start != self.stop:
            i = self.start
            if n.is_infinite:
                while True:
                    yield i
                    i += self.step
            else:
                for _ in range(int(n)):
                    yield i
                    i += self.step

    def __len__(self):
        rv = self.size
        if rv is S.Infinity:
            raise ValueError("Use .size to get the length of an infinite Range")
        return int(rv)

    def __getitem__(self, i):
        if not isinstance(i, slice):
            return _r._range_getitem(self, int(i))
        rv = _sv1_range_slice(self, i)
        return self if rv == self else rv


# `__bool__` (the shared native operation).
_r._native_install(Range, "Range")
_r._native_install(Set, "Set")
_r._native_install(Union, "Union")
for _native_set_class in (
    FiniteSet,
    Intersection,
    Complement,
    SymmetricDifference,
    ProductSet,
    EmptySet,
    UniversalSet,
    Integers,
    Naturals,
):
    _r._native_install(_native_set_class, _native_set_class.__name__)
del _native_set_class


# -- DisjointUnion -----------------------------------------------------------------


class DisjointUnion(Set):
    """``DisjointUnion(*sets)``: the pairs ``(element, i)`` with
    ``element`` in the ``i``-th set."""

    __slots__ = ()

    def __new__(cls, *sets):
        return _r._set_new("DisjointUnion", [sympify(s) for s in sets])

    @property
    def sets(self):
        return self.args

    @property
    def is_iterable(self):
        if self.is_empty:
            return False
        iter_flag = True
        for set_i in self.sets:
            if not set_i.is_empty:
                iter_flag = iter_flag and set_i.is_iterable
        return iter_flag

    def rewrite(self, *args, deep=True, **hints):
        if args and (args[-1] is Union or args[-1] == "Union"):
            return _sv1_set_expr("rewrite_union", self)
        return super().rewrite(*args, deep=deep, **hints)

    def __iter__(self):
        if self.is_iterable:
            iters = [_iproduct(s, {_core.Integer(i)}) for i, s in enumerate(self.sets)]
            return iter(_roundrobin(*iters))
        raise ValueError(f"'{self}' is not iterable.")

    def __len__(self):
        if self.is_finite_set:
            return sum(len(s) for s in self.sets)
        raise ValueError(f"'{self}' is not a finite set.")


_SETS = (
    Set,
    EmptySet,
    UniversalSet,
    Reals,
    Naturals,
    Naturals0,
    Integers,
    Rationals,
    Interval,
    FiniteSet,
    Union,
    Intersection,
    Complement,
    SymmetricDifference,
    ProductSet,
    Range,
    DisjointUnion,
)
_r._register_more({c.__name__: c for c in _SETS})
for _c in _SETS[1:8]:
    _SINGLETON_CLASSES[_c.__name__] = _c


# The shared native operation.
imageset = _r._native_function("imageset", sys.modules[__name__])


from sympy_bela.sets.conditionset import ConditionSet
from sympy_bela.sets.contains import Contains
from sympy_bela.sets.fancysets import (
    ComplexRegion,
    ImageSet,
)
from sympy_bela.sets.ordinals import OmegaPower, Ordinal, ord0
from sympy_bela.sets.powerset import PowerSet
from sympy_bela.sets.setexpr import SetExpr as _SetExpr  # noqa: F401 - registers the class

_SINGLETON_SETS = (
    "Complexes",
    "EmptySet",
    "Integers",
    "Naturals",
    "Naturals0",
    "Rationals",
    "Reals",
    "UniversalSet",
)


def _singleton_set(name):
    """``S.<name>``: what a pickled singleton set loads as."""
    return getattr(S, name)


def _reduce_singleton(self):
    return (_singleton_set, (type(self).__name__,))


# The module names below are rebound to the instances, so pickle can't find
# the classes by name; pickle the instances as their singletons instead.
for _name in _SINGLETON_SETS:
    type(getattr(S, _name)).__reduce__ = _reduce_singleton
del _name

# As in ``sympy.sets``, the singleton sets are exported as their instances
# (the classes stay in ``sympy_bela.sets.fancysets``).
Complexes = S.Complexes
EmptySet = S.EmptySet
Integers = S.Integers
Naturals = S.Naturals
Naturals0 = S.Naturals0
Rationals = S.Rationals
Reals = S.Reals
UniversalSet = S.UniversalSet

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(Complement, "Complement")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(FiniteSet, "FiniteSet")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(ProductSet, "ProductSet")

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(SymmetricDifference, "SymmetricDifference")
