"""User subclasses of ``Number`` are numbers whose arithmetic, comparisons,
value and order are their own methods, as in SymPy: ``Add`` and ``Mul``
take one as their coefficient (combining it with ``coeff + o`` and
``coeff * o``), ``evalf`` uses ``_as_mpf_val``, relationals use
``is_comparable`` and the value, ``Abs`` and ``-x`` use ``__neg__``, and
sorting compares two numbers with ``<``. The classes here are shaped like
PyTorch's ``int_oo`` (``torch/utils/_sympy/numbers.py``), a finite rational
and a symbolic constant (an ``AtomicExpr`` declaring ``is_number``); every
result is compared with live SymPy's."""

import mpmath.libmp as mlib
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected


def _classes(m):
    from importlib import import_module

    S = m.S
    sympifyit = import_module(m.__name__ + ".core.decorators")._sympifyit
    gp = import_module(m.__name__ + ".core.parameters").global_parameters
    Number = m.Number

    class IntInf(Number):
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
            return "int_oo"

        def _eval_subs(self, old, new):
            if self == old:
                return new
            return None

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other in (S.Infinity, S.NegativeInfinity):
                    return other
                if isinstance(other, NegIntInf) or other is S.NaN:
                    return S.NaN
                return self
            return Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __sub__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other is S.Infinity:
                    return S.NegativeInfinity
                if other is S.NegativeInfinity:
                    return S.Infinity
                if isinstance(other, IntInf) or other is S.NaN:
                    return S.NaN
                return self
            return Number.__sub__(self, other)

        @sympifyit("other", NotImplemented)
        def __rsub__(self, other):
            return (-self).__add__(other)

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other.is_zero or other is S.NaN:
                    return S.NaN
                if other.is_extended_positive:
                    return self
                return NegIntInf()
            return Number.__mul__(self, other)

        __rmul__ = __mul__

        def __abs__(self):
            return self

        def __neg__(self):
            return NegIntInf()

        def _eval_power(self, expt):
            if expt.is_extended_positive:
                return self
            if expt.is_extended_negative:
                return S.Zero
            return None

        def _as_mpf_val(self, prec):
            return mlib.finf

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, IntInf)

        def __ne__(self, other):
            return not isinstance(other, IntInf)

        def __gt__(self, other):
            return (
                m.false if other is S.Infinity or isinstance(other, IntInf) else m.true
            )

        def __ge__(self, other):
            return m.false if other is S.Infinity else m.true

        def __lt__(self, other):
            return m.true if other is S.Infinity else m.false

        def __le__(self, other):
            return (
                m.true if other is S.Infinity or isinstance(other, IntInf) else m.false
            )

        def floor(self):
            return self

        def ceiling(self):
            return self

    class NegIntInf(Number):
        is_integer = True
        is_commutative = True
        is_number = True
        is_extended_real = True
        is_comparable = True
        is_extended_negative = True
        is_prime = False
        _op_priority = 100.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "-int_oo"

        def _eval_subs(self, old, new):
            if self == old:
                return new
            return None

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other is S.Infinity:
                    return S.Infinity
                if isinstance(other, IntInf) or other is S.NaN:
                    return S.NaN
                return self
            return Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __sub__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other is S.NegativeInfinity:
                    return S.Infinity
                if isinstance(other, NegIntInf) or other is S.NaN:
                    return S.NaN
                return self
            return Number.__sub__(self, other)

        @sympifyit("other", NotImplemented)
        def __rsub__(self, other):
            return (-self).__add__(other)

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                if other.is_zero or other is S.NaN:
                    return S.NaN
                if other.is_extended_positive:
                    return self
                return IntInf()
            return Number.__mul__(self, other)

        __rmul__ = __mul__

        def __abs__(self):
            return IntInf()

        def __neg__(self):
            return IntInf()

        def _as_mpf_val(self, prec):
            return mlib.fninf

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, NegIntInf)

        def __ne__(self, other):
            return not isinstance(other, NegIntInf)

        def __gt__(self, other):
            return m.true if other is S.NegativeInfinity else m.false

        def __ge__(self, other):
            return (
                m.true
                if other is S.NegativeInfinity or isinstance(other, NegIntInf)
                else m.false
            )

        def __lt__(self, other):
            return (
                m.false
                if other is S.NegativeInfinity or isinstance(other, NegIntInf)
                else m.true
            )

        def __le__(self, other):
            return m.false if other is S.NegativeInfinity else m.true

        def floor(self):
            return self

        def ceiling(self):
            return self

    class Third(Number):
        """The rational 1/3 as a class of its own, deferring to
        ``Rational(1, 3)`` for its arithmetic and comparisons."""

        is_rational = True
        is_commutative = True
        is_number = True
        is_positive = True
        _op_priority = 50.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "third"

        @staticmethod
        def _value():
            return m.Rational(1, 3)

        def _as_mpf_val(self, prec):
            return mlib.from_rational(1, 3, prec, mlib.round_nearest)

        def __neg__(self):
            return -self._value()

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                return self._value() + other
            return Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, Number) and gp.evaluate:
                return self._value() * other
            return Number.__mul__(self, other)

        __rmul__ = __mul__

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Third)

        def __ne__(self, other):
            return not isinstance(other, Third)

        def __lt__(self, other):
            return self._value() < other

        def __le__(self, other):
            return self._value() <= other

        def __gt__(self, other):
            return self._value() > other

        def __ge__(self, other):
            return self._value() >= other

        def floor(self):
            return S.Zero

        def ceiling(self):
            return S.One

    class Gauss(m.AtomicExpr):
        """A symbolic constant (Gauss's constant) that declares itself a
        number without being a ``NumberSymbol``."""

        is_number = True
        is_real = True
        is_positive = True
        is_commutative = True
        __slots__ = ()

        def _sympystr(self, printer):
            return "G"

        def _eval_evalf(self, prec):
            return m.Float(
                "0.83462684167407318628142973279904680899399301349", precision=prec
            )

    class Incomparable(Gauss):
        """Declares itself not comparable, shadowing the computed property."""

        is_comparable = False
        __slots__ = ()

        def _sympystr(self, printer):
            return "H"

    return IntInf(), NegIntInf(), Third(), Gauss(), Incomparable()


CASES = [
    # the differences reported with PyTorch's int_oo
    "oo_ + s",
    "s - oo_",
    "m.Gt(oo_, 5)",
    "m.Abs(-oo_)",
    "oo_.evalf()",
    "(2*s).subs(s, oo_)",
    # arithmetic and canonical form
    "(s + oo_).args",
    "(s - oo_).args",
    "oo_ + 1",
    "oo_ + s + 1",
    "m.Add(s, oo_, 3)",
    "m.Add(3, s, oo_)",
    "m.Mul(oo_, s, 2)",
    "2*oo_",
    "-oo_",
    "m.Mul(-1, oo_)",
    "oo_*s",
    "(oo_*s).args",
    "-oo_*s",
    "s*oo_ + 3",
    "s + 2*oo_",
    "s + s*oo_",
    "x + oo_",
    "oo_ - 1",
    "m.Add(oo_, noo)",
    "m.Add(oo_, m.oo)",
    "m.Add(m.oo, oo_)",
    "m.Add(m.Float(1.5), oo_)",
    "m.Float(1.5) + oo_",
    "oo_ + m.Float(1.5)",
    "m.Float(1.5) - oo_",
    "m.Float(2.0)*third",
    "m.oo*oo_",
    "m.oo*noo",
    "m.oo + third",
    "m.oo - oo_",
    "-m.oo + oo_",
    "m.Mul(m.Float(1.5), oo_)",
    "m.Mul(m.oo, noo)",
    "m.Mul(0, oo_)",
    "m.expand((s + oo_)*2)",
    "oo_*(s + 1)",
    "m.srepr(s + oo_)",
    "(s + oo_).as_ordered_terms()",
    "(s + oo_).as_coeff_Add()",
    "(oo_*s).as_coeff_Mul()",
    "oo_**2",
    "m.floor(oo_)",
    "m.ceiling(noo)",
    # substitution
    "(s + 1).subs(s, oo_)",
    "m.Add(s, noo).subs(s, 3)",
    "(s*t).subs(s, oo_)",
    "(s + t).subs({s: oo_, t: noo})",
    "m.Max(s, 3).subs(s, oo_)",
    # relationals
    "m.Lt(oo_, 5)",
    "m.Ge(noo, s)",
    "m.Le(noo, s)",
    "m.Lt(s, oo_)",
    "m.Gt(oo_, s)",
    "m.Gt(oo_, m.oo)",
    "m.Lt(noo, -m.oo)",
    "m.Eq(oo_, oo_)",
    "m.Ne(oo_, 5)",
    "oo_ > s",
    "oo_ < 5",
    "m.Max(s, oo_)",
    "m.Min(s, noo)",
    "m.Max(3, oo_, noo)",
    "m.Max(oo_, s + 1)",
    "m.Piecewise((oo_, s > 2), (0, True))",
    # value, absolute value, sign
    "m.N(oo_)",
    "(s + oo_).evalf()",
    "float(oo_)",
    "m.Abs(oo_)",
    "m.sign(noo)",
    "m.Abs(noo*s)",
    # assumptions and properties
    "oo_.is_number",
    "oo_.is_comparable",
    "oo_.is_finite",
    "oo_.is_positive",
    "(s + oo_).is_number",
    "(s + oo_).is_positive",
    "(oo_ + 1).is_integer",
    # sorting
    "sorted([oo_, 3, noo, m.Rational(1, 2), m.oo], key=m.default_sort_key)",
    "sorted([s, oo_, 2, x], key=m.default_sort_key)",
    "m.FiniteSet(oo_, 3, noo)",
    "m.Interval(0, oo_)",
    # a finite rational-like Number subclass
    "third + s",
    "(third + s).args",
    "2*third",
    "third*s",
    "(third*s).args",
    "third + third",
    "m.Add(third, 1, s)",
    "-third",
    "m.Abs(-third)",
    "third.evalf()",
    "m.Float(0.5) + third",
    "m.Gt(third, m.Rational(1, 4))",
    "m.Lt(third, 0.3)",
    "m.Max(third, m.Rational(1, 4))",
    "sorted([third, m.Rational(1, 2), 0, m.Rational(1, 4)], key=m.default_sort_key)",
    "sorted([third, oo_, -1], key=m.default_sort_key)",
    "(s*third).subs(s, 3)",
    "(s + 1).subs(s, third)",
    "third.is_rational",
    # a symbolic constant declaring is_number
    "gauss.is_number",
    "gauss.is_comparable",
    "(gauss + 1).is_number",
    "(gauss*s).is_number",
    "m.Gt(gauss, m.Rational(1, 2))",
    "gauss > 1",
    "m.Max(gauss, 1)",
    "gauss + s + 1",
    "2*gauss + 1",
    "(2*gauss + 1).evalf()",
    "sorted([gauss, 1, s], key=m.default_sort_key)",
    "incomparable.is_comparable",
    "incomparable.is_number",
    "m.Gt(incomparable, m.Rational(1, 2))",
    "m.Max(incomparable, 1)",
]


def _report(m):
    oo_, noo, third, gauss, incomparable = _classes(m)
    s, t = m.symbols("s t", integer=True, positive=True)
    x = m.Symbol("x")
    env = {
        "m": m,
        "oo_": oo_,
        "noo": noo,
        "third": third,
        "gauss": gauss,
        "incomparable": incomparable,
        "s": s,
        "t": t,
        "x": x,
    }
    out = []
    for case in CASES:
        try:
            r = eval(case, env)
            out.append(str(r))
        except Exception as e:  # noqa: BLE001 - compared with SymPy's
            out.append(f"{type(e).__name__}: {e}")
    return out


@pytest.fixture(scope="module")
def reports():
    return _report(sympy_bela), _report(sympy)


@pytest.mark.parametrize("i", range(len(CASES)), ids=CASES)
def test_number_subclass_as_sympy(reports, i):
    got, want = reports
    assert got[i] == display_expected(__name__, want[i])


def test_reported_torch_differences():
    got = dict(zip(CASES, _report(sympy_bela)))
    assert got["oo_ + s"] == "s + int_oo"
    assert got["s - oo_"] == "s - int_oo"
    assert got["m.Gt(oo_, 5)"] == "True"
    assert got["m.Abs(-oo_)"] == "int_oo"
    assert got["oo_.evalf()"] == "oo"
    assert got["(2*s).subs(s, oo_)"] == "int_oo"


def _incomplete(m):
    """Subclasses missing what SymPy's ``Number`` leaves abstract fail as
    in SymPy: ``__neg__`` and ``_as_mpf_val`` raise ``NotImplementedError``,
    and without a higher ``_op_priority`` a native number's operator
    recurses through ``Add.flatten`` (``RecursionError``), except with the
    identity, which ``AssocOp`` drops."""
    from importlib import import_module

    sympifyit = import_module(m.__name__ + ".core.decorators")._sympifyit

    class Bare(m.Number):
        is_commutative = True
        _op_priority = 20.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "bare"

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Bare)

        @sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, m.Number):
                return self
            return m.Number.__add__(self, other)

        __radd__ = __add__

        @sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, m.Number):
                return self
            return m.Number.__mul__(self, other)

        __rmul__ = __mul__

    class Loops(m.Number):
        is_commutative = True
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "loops"

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Loops)

    bare, loops = Bare(), Loops()
    x = m.Symbol("x")
    out = []
    for f in [
        lambda: str(bare + x),
        lambda: 2 * bare,
        lambda: -bare,
        lambda: bare.evalf(),
        lambda: m.Gt(bare, 1),
        lambda: sorted([bare, 1], key=m.default_sort_key),
        lambda: float(bare),
        lambda: m.Add(x, loops).args,
        lambda: loops + 1,
        lambda: 2 * loops,
        lambda: m.Mul(loops, 2),
        lambda: -loops,
        lambda: loops.evalf(),
    ]:
        try:
            out.append(str(f()))
        except Exception as e:  # noqa: BLE001 - compared with SymPy's
            out.append(type(e).__name__)
    return out


def test_incomplete_number_subclasses_fail_as_sympy():
    assert _incomplete(sympy_bela) == _incomplete(sympy)
