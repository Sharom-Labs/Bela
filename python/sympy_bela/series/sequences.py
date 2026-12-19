"""SymPy's ``sympy.series.sequences``: ``SeqPer``, ``SeqFormula``,
``RecursiveSeq``, ``SeqAdd``, ``SeqMul``, ``S.EmptySequence`` and
``sequence``. Construction, terms and operations are in Rust
(``bela_series::sequences``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.series as _s
from sympy_bela.core import Basic, sympify
from sympy_bela.core.relational import Eq
from sympy_bela.core.singleton import _SINGLETON_CLASSES

__all__ = [
    "EmptySequence",
    "RecursiveSeq",
    "SeqAdd",
    "SeqBase",
    "SeqExpr",
    "SeqExprOp",
    "SeqFormula",
    "SeqMul",
    "SeqPer",
    "sequence",
]


class SeqBase(Basic):
    """The base class of sequences."""

    __slots__ = ()
    is_commutative = True
    _op_priority = 15

    def __reduce__(self):
        return (type(self), self.args)

    @staticmethod
    def _start_key(expr):
        try:
            return expr.start
        except NotImplementedError:
            from sympy_bela.core import S

            return S.Infinity

    @property
    def gen(self):
        """The generator of the sequence."""
        return _s.seq_gen(self)

    @property
    def interval(self):
        """The interval of indices on which the sequence is defined."""
        return _s.seq_interval(self)

    @property
    def start(self):
        """The first index."""
        return _s.seq_start(self)

    @property
    def stop(self):
        """The last index."""
        return _s.seq_stop(self)

    @property
    def length(self):
        """The number of terms."""
        return _s.seq_length(self)

    @property
    def variables(self):
        """The bound variables."""
        return _s.seq_variables(self)

    def _ith_point(self, i):
        return _s.seq_ith_point(self, i)

    def __add__(self, other):
        if not isinstance(other, SeqBase):
            raise TypeError(f"cannot add sequence and {type(other)}")
        return SeqAdd(self, other)

    def __radd__(self, other):
        return self + other

    def __sub__(self, other):
        if not isinstance(other, SeqBase):
            raise TypeError(f"cannot subtract sequence and {type(other)}")
        return SeqAdd(self, -other)

    def __rsub__(self, other):
        return (-self) + other

    def __neg__(self):
        return self.coeff_mul(-1)

    def __mul__(self, other):
        if not isinstance(other, SeqBase):
            raise TypeError(f"cannot multiply sequence and {type(other)}")
        return SeqMul(self, other)

    def __rmul__(self, other):
        return self * other

    def __iter__(self):
        return _s.seq_iter(self)

    def __getitem__(self, index):
        return _s.seq_getitem(self, index)


class EmptySequence(SeqBase):
    """The empty sequence, ``S.EmptySequence``."""

    __slots__ = ()

    def __new__(cls):
        return _s.seq_raw("EmptySequence")

    def __reduce__(self):
        return (type(self), ())


class SeqExpr(SeqBase):
    """A sequence given by a generator and ``(x, start, stop)``."""

    __slots__ = ()

    def __new__(cls, *args):
        return _s.seq_raw(cls.__name__, *args)


class SeqPer(SeqExpr):
    """A periodic sequence: ``SeqPer((1, 2, 3), (n, 0, oo))``."""

    __slots__ = ()

    def __new__(cls, periodical, limits=None):
        return _s.seq_per_new(sympify(periodical), limits)

    @property
    def period(self):
        """The length of the period."""
        return len(self.gen)

    @property
    def periodical(self):
        """The repeated terms."""
        return self.gen


class SeqFormula(SeqExpr):
    """A sequence given by a formula: ``SeqFormula(n**2, (n, 0, 5))``."""

    __slots__ = ()

    def __new__(cls, formula, limits=None):
        return _s.seq_formula_new(sympify(formula), limits)

    @property
    def formula(self):
        """The formula of the terms."""
        return self.gen


_r._native_install(SeqFormula, "SeqFormula")


class RecursiveSeq(SeqBase):
    """A sequence given by a recurrence:
    ``RecursiveSeq(y(n - 1) + y(n - 2), y(n), n, [0, 1])``."""

    __slots__ = ()

    def __new__(cls, recurrence, yn, n, initial=None, start=0):
        return _s.recursive_seq_new(recurrence, yn, n, initial, start)

    @property
    def _recurrence(self):
        return self.args[0]

    @property
    def recurrence(self):
        """The recurrence, ``Eq(yn, recurrence)``."""
        return Eq(self.yn, self.args[0])

    @property
    def yn(self):
        """The term ``y(n)``."""
        return self.args[1]

    @property
    def y(self):
        """The undefined function of the sequence."""
        return self.yn.func

    @property
    def n(self):
        """The variable of the recurrence."""
        return self.args[2]

    @property
    def initial(self):
        """The initial terms."""
        return self.args[3]

    @property
    def degree(self):
        """The order of the recurrence."""
        return sympify(len(self.args[3]))

    @property
    def cache(self):
        """The initial terms keyed by ``y(start + k)``."""
        return {self.y(self.start + k): v for k, v in enumerate(self.initial)}


class SeqExprOp(SeqBase):
    """An operation on sequences, with the sequences as arguments."""

    __slots__ = ()

    def __new__(cls, *args):
        return _s.seq_raw(cls.__name__, *args)


class SeqAdd(SeqExprOp):
    """The termwise sum of sequences."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _s.seq_add_new(*args, evaluate=kwargs.get("evaluate"))

    @staticmethod
    def reduce(args):
        return _s.seq_add_new(*args, evaluate=True)


class SeqMul(SeqExprOp):
    """The termwise product of sequences."""

    __slots__ = ()

    def __new__(cls, *args, **kwargs):
        return _s.seq_mul_new(*args, evaluate=kwargs.get("evaluate"))

    @staticmethod
    def reduce(args):
        return _s.seq_mul_new(*args, evaluate=True)


sequence = _r._native_function("sequence", sys.modules[__name__])


_CLASSES = (
    EmptySequence,
    SeqExpr,
    SeqPer,
    SeqFormula,
    RecursiveSeq,
    SeqExprOp,
    SeqAdd,
    SeqMul,
)
_r._register_more({c.__name__: c for c in _CLASSES})
_SINGLETON_CLASSES["EmptySequence"] = EmptySequence

_r._native_install(SeqBase, "SeqBase")

for _cls in (SeqPer, SeqFormula, EmptySequence):
    _r._native_install(_cls, _cls.__name__)
