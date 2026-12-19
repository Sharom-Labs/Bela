"""Class shell for native classical dyadic arithmetic."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.printing.defaults import Printable

__all__ = ["Dyadic"]


class Dyadic(Printable, EvalfMixin):
    is_number = False

    @property
    def func(self):
        return Dyadic

    def __add__(self, other):
        return _r._pd_arith(self, "add", other)

    __radd__ = __add__

    def __mul__(self, other):
        return _r._pd_arith(self, "mul", other)

    __rmul__ = __mul__

    def __truediv__(self, other):
        return _r._pd_arith(self, "div", other)

    def __eq__(self, other):
        return _r._pd_arith(self, "eq", other)

    def __ne__(self, other):
        return not self == other

    def __neg__(self):
        return self * -1

    def __sub__(self, other):
        return self + other * -1

    def __rsub__(self, other):
        return -self + other

    def dot(self, other):
        return _r._pd_product(self, other, "dot")

    __and__ = dot

    def cross(self, other):
        return _r._pd_product(self, other, "cross")

    __xor__ = cross

    def express(self, frame1, frame2=None):
        return _r._vector_express(self, frame1, frame2, False)

    def to_matrix(self, reference_frame, second_reference_frame=None):
        return _r._pd_matrix(self, reference_frame, second_reference_frame)

    def dt(self, frame):
        return _r._vector_time(self, frame, 1)

    def doit(self, **hints):
        return _r._pd_map(self, "doit", (), hints)

    def simplify(self):
        return _r._pd_map(self, "simplify", (), {})

    def subs(self, *args, **kwargs):
        return _r._pd_map(self, "subs", args, kwargs)

    def xreplace(self, rule):
        return _r._pd_map(self, "xreplace", (rule,), {})

    def applyfunc(self, f):
        return _r._pd_map(self, "applyfunc", (f,), {})

    def _eval_evalf(self, prec):
        return _r._pd_eval(self, prec)

    def _pretty(self, printer):
        return _DyadicPretty(self, printer)

    def _sympystr(self, printer):
        return _r._pd_format(self, printer, False)

    def _latex(self, printer):
        return _r._pd_format(self, printer, True)


def _check_dyadic(other):
    return _r._pd_check(other)


class _DyadicPretty:
    baseline = 0

    def __init__(self, expr, printer):
        self.expr = expr
        self.printer = printer

    def render(self, *args, **kwargs):
        return _r._pd_pretty(self.expr, self.printer)


_r._native_install(Dyadic, "PhysicsDyadic")
