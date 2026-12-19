"""A ``Number`` subclass with a higher ``_op_priority`` whose own operators
fall back to the inherited ones explicitly (``Number.__mul__(self,
other)``, as PyTorch's ``int_oo`` does for a non-number operand) gets
SymPy's ``Expr`` arithmetic from that call, not ``NotImplemented`` (which
sent Python back into the subclass's method without end)."""

import sympy
import sympy_bela.sympy as sympy_bela


def _classes(m):
    class Big(m.Number):
        is_integer = True
        is_commutative = True
        is_number = True
        is_extended_real = True
        is_comparable = True
        is_extended_positive = True
        _op_priority = 100.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def _sympystr(self, printer):
            return "big"

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Big)

        def __ne__(self, other):
            return not isinstance(other, Big)

        @m.core.decorators._sympifyit("other", NotImplemented)
        def __add__(self, other):
            if isinstance(other, m.Number):
                return self
            return m.Number.__add__(self, other)

        __radd__ = __add__

        @m.core.decorators._sympifyit("other", NotImplemented)
        def __mul__(self, other):
            if isinstance(other, m.Number):
                return self
            return m.Number.__mul__(self, other)

        __rmul__ = __mul__

    class Declines(m.Number):
        """Declines every operation: unsupported, as in SymPy."""

        is_number = True
        _op_priority = 100.0
        __slots__ = ()

        def __new__(cls):
            return m.AtomicExpr.__new__(cls)

        def __hash__(self):
            return super().__hash__()

        def __eq__(self, other):
            return isinstance(other, Declines)

        def __mul__(self, other):
            return NotImplemented

        __rmul__ = __mul__

    return Big(), Declines()


def _report(m):
    big, declines = _classes(m)
    x = m.Symbol("x")
    out = []
    for f in [
        lambda: big * x,
        lambda: x * big,
        lambda: big * 3,
        lambda: 3 * big,
        lambda: big + x,
        lambda: x + big,
        lambda: big + 2,
        lambda: declines * x,
        lambda: x * declines,
    ]:
        try:
            r = f()
            out.append((type(r).__name__, sorted(map(str, r.args))))
        except Exception as e:  # noqa: BLE001 - compared with SymPy's
            out.append(type(e).__name__)
    return out


def test_explicit_super_arithmetic_as_sympy():
    got = _report(sympy_bela)
    assert got == _report(sympy)
    assert got[0] == ("Mul", ["big", "x"])
