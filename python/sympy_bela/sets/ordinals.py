"""SymPy's ``sympy.sets.ordinals``: ordinals in Cantor normal form
(``Ordinal``, ``OmegaPower``, ``ord0`` and ``omega``), shells over
``bela_sets::ordinals``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

_sv1_new = _r._native_function("slim_sv1_ordinal_new")
_sv1_cmp = _r._native_function("slim_sv1_ordinal_cmp")
_sv1_arith = _r._native_function("slim_sv1_ordinal_arith")
from sympy_bela.core import Basic, SympifyError, sympify

__all__ = ["OmegaPower", "Ordinal", "OrdinalOmega", "OrdinalZero", "omega", "ord0"]


def _operand(other):
    """``other`` as a bela object, or None when it can't be one."""
    if isinstance(other, Basic):
        return other
    try:
        return sympify(other, strict=True)
    except SympifyError:
        return None


def _cmp(op, omega_power=False):
    def method(self, other):
        o = _operand(other)
        if o is None:
            return NotImplemented
        r = _sv1_cmp(op, self, o, omega_power)
        return NotImplemented if r is None else r

    return method


def _arith(op, reflected=False):
    def method(self, other):
        o = _operand(other)
        if o is None:
            return NotImplemented
        r = _sv1_arith(op, self, o, reflected)
        return NotImplemented if r is None else r

    return method


class OmegaPower(Basic):
    """``OmegaPower(a, b)``: the term ``w**a*b`` of an ordinal, ``a`` an
    ordinal and ``b`` a positive integer."""

    __slots__ = ()

    def __new__(cls, a, b):
        return _sv1_new("OmegaPower", [_ord_arg(a), _ord_arg(b)])

    @property
    def exp(self):
        return self.args[0]

    @property
    def mult(self):
        return self.args[1]

    __eq__ = _cmp("==", omega_power=True)
    __lt__ = _cmp("<", omega_power=True)

    def __ne__(self, other):
        r = self.__eq__(other)
        return r if r is NotImplemented else not r

    def __hash__(self):
        return Basic.__hash__(self)


def _ord_arg(a):
    """An argument of ``OmegaPower`` as bela takes it (TypeError when it
    can't be one)."""
    o = _operand(a)
    if o is None:
        raise TypeError("multiplicity must be a positive integer")
    return o


class Ordinal(Basic):
    """An ordinal in Cantor normal form: ``Ordinal(*terms)``, the
    ``OmegaPower`` terms in decreasing order."""

    __slots__ = ()

    def __new__(cls, *terms):
        return _sv1_new("Ordinal", [_ord_arg(t) for t in terms])

    @property
    def terms(self):
        return tuple(_r._ordinal_terms(self))

    @property
    def leading_term(self):
        return _r._ordinal_term("leading_term", self)

    @property
    def trailing_term(self):
        return _r._ordinal_term("trailing_term", self)

    @property
    def is_successor_ordinal(self):
        return _r._ordinal_is("is_successor_ordinal", self)

    @property
    def is_limit_ordinal(self):
        return _r._ordinal_is("is_limit_ordinal", self)

    @property
    def degree(self):
        return self.leading_term.exp

    __eq__ = _cmp("==")
    __lt__ = _cmp("<")
    __le__ = _cmp("<=")
    __gt__ = _cmp(">")
    __ge__ = _cmp(">=")

    def __ne__(self, other):
        r = self.__eq__(other)
        return r if r is NotImplemented else not r

    def __hash__(self):
        return hash(self.args)

    def __str__(self):
        return _r._ordinal_str(self)

    __repr__ = __str__

    __add__ = _arith("add")
    __radd__ = _arith("add", reflected=True)
    __mul__ = _arith("mul")
    __rmul__ = _arith("mul", reflected=True)
    __pow__ = _arith("pow")


class OrdinalZero(Ordinal):
    """The ordinal zero, ``ord0``."""

    __slots__ = ()

    def __new__(cls):
        return _sv1_new("ord0", [])


class OrdinalOmega(Ordinal):
    """The ordinal ``omega``, the base of the Cantor normal form."""

    __slots__ = ()

    def __new__(cls):
        return _sv1_new("omega", [])


_r._register_more(
    {c.__name__: c for c in (Ordinal, OrdinalZero, OrdinalOmega, OmegaPower)}
)

ord0 = OrdinalZero()
omega = OrdinalOmega()

import sympy_bela._sympy_bela as _r4n

_r4n._native_install(Ordinal, "Ordinal")
