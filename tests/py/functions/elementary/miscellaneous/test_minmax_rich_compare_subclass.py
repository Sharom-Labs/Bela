"""``Min`` and ``Max`` compare their arguments with Python's operators
(``MinMaxBase._is_connected`` evaluates ``x >= y``), so a user ``Number``
subclass with rich comparisons of its own decides them, as PyTorch's
``int_oo`` does: ``Min(int_oo, 1024)`` is 1024."""

import mpmath.libmp as mlib
import sympy
import sympy_bela.sympy as sympy_bela


def _classes(m):
    S = m.S
    sympifyit = m.core.decorators._sympifyit
    evaluating = m.core.parameters.global_parameters

    class Big(m.Number):
        """An integer infinity shaped like PyTorch's ``IntInfinity``."""

        is_integer = True
        is_commutative = True
        is_number = True
        is_extended_real = True
        is_comparable = True
        is_extended_positive = True
        is_prime = False
        _op_priority = 100.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "big"

        def _as_mpf_val(self, prec):
            return mlib.finf

        def __neg__(self):
            return NegBig()

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other in (S.Infinity, S.NegativeInfinity):
                    return other
                if isinstance(other, NegBig) or other is S.NaN:
                    return S.NaN
                return self
            return m.Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __sub__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other is S.Infinity:
                    return S.NegativeInfinity
                if other is S.NegativeInfinity:
                    return S.Infinity
                if isinstance(other, Big) or other is S.NaN:
                    return S.NaN
                return self
            return m.Number.__sub__(self, other)

        @sympifyit("other", NotImplemented)
        def __rsub__(self, other):
            return (-self).__add__(other)

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other.is_zero or other is S.NaN:
                    return S.NaN
                return self if other.is_extended_positive else NegBig()
            return m.Number.__mul__(self, other)

        __rmul__ = __mul__

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Big)

        def __ne__(self, other):
            return not isinstance(other, Big)

        def __gt__(self, other):
            return m.false if other is S.Infinity or isinstance(other, Big) else m.true

        def __ge__(self, other):
            return m.false if other is S.Infinity else m.true

        def __lt__(self, other):
            return m.true if other is S.Infinity else m.false

        def __le__(self, other):
            return m.true if other is S.Infinity or isinstance(other, Big) else m.false

    class NegBig(m.Number):
        is_integer = True
        is_commutative = True
        is_number = True
        is_extended_real = True
        is_comparable = True
        is_extended_negative = True
        _op_priority = 100.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "-big"

        def _as_mpf_val(self, prec):
            return mlib.fninf

        def __neg__(self):
            return Big()

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other in (S.Infinity, S.NegativeInfinity):
                    return other
                if isinstance(other, Big) or other is S.NaN:
                    return S.NaN
                return self
            return m.Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __sub__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other is S.Infinity:
                    return S.NegativeInfinity
                if other is S.NegativeInfinity:
                    return S.Infinity
                if isinstance(other, NegBig) or other is S.NaN:
                    return S.NaN
                return self
            return m.Number.__sub__(self, other)

        @sympifyit("other", NotImplemented)
        def __rsub__(self, other):
            return (-self).__add__(other)

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, m.Number) and evaluating.evaluate:
                if other.is_zero or other is S.NaN:
                    return S.NaN
                return self if other.is_extended_positive else Big()
            return m.Number.__mul__(self, other)

        __rmul__ = __mul__

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, NegBig)

        def __ne__(self, other):
            return not isinstance(other, NegBig)

        def __gt__(self, other):
            return m.true if other is S.NegativeInfinity else m.false

        def __ge__(self, other):
            return (
                m.true
                if other is S.NegativeInfinity or isinstance(other, NegBig)
                else m.false
            )

        def __lt__(self, other):
            return (
                m.false
                if other is S.NegativeInfinity or isinstance(other, NegBig)
                else m.true
            )

        def __le__(self, other):
            return m.false if other is S.NegativeInfinity else m.true

    class Opaque(m.AtomicExpr):
        """A real atom whose comparisons raise TypeError: never connected."""

        is_extended_real = True
        __slots__ = ()

        def _sympystr(self, printer):
            return "opaque"

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Opaque)

        def __ne__(self, other):
            return not isinstance(other, Opaque)

        def _fail(self, other):
            raise TypeError("cannot compare")

        __gt__ = __ge__ = __lt__ = __le__ = _fail

    return Big(), NegBig(), Opaque()


def _cases(m):
    big, negbig, opaque = _classes(m)
    x = m.Symbol("x")
    n = m.Symbol("n", integer=True, positive=True)
    exprs = [
        lambda: m.Min(big, 1024),
        lambda: m.Min(1024, big),
        lambda: m.Max(big, 1024),
        lambda: m.Max(1024, big),
        lambda: m.Max(negbig, 5),
        lambda: m.Min(negbig, 5),
        lambda: m.Min(-big, 5),
        lambda: m.Max(big, 5, 7),
        lambda: m.Min(big, 5, 7),
        lambda: m.Min(big, m.oo),
        lambda: m.Max(big, m.oo),
        lambda: m.Min(big, x),
        lambda: m.Max(negbig, n),
        lambda: m.Min(big, negbig),
        lambda: m.Max(big, negbig),
        lambda: m.Min(big, m.Rational(1, 2)),
        lambda: m.Max(opaque, 3),
        lambda: m.Min(opaque, 3),
    ]
    out = []
    for f in exprs:
        try:
            out.append(str(f()))
        except Exception as e:  # noqa: BLE001 - compared with SymPy's
            out.append(f"{type(e).__name__}: {e}")
    return out


def test_minmax_number_subclass_rich_comparisons_as_sympy():
    got = _cases(sympy_bela)
    assert got == _cases(sympy)
    assert got[0] == got[1] == "1024"
    assert got[4] == "5"
