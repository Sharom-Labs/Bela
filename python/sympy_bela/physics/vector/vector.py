"""Classical-mechanics vectors over native matrix component arithmetic."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.matrices.immutable import ImmutableMatrix as Matrix  # noqa: F401 - live source global
from sympy_bela.printing.defaults import Printable
from sympy_bela.sympy import acos, sqrt  # noqa: F401 - live source scalar constructors

__all__ = ["Vector"]


class Vector(Printable, EvalfMixin):
    simp = False
    is_number = False

    @property
    def func(self):
        return Vector

    def __hash__(self):
        return _r._pv_hash(self)

    def __add__(self, other):
        return _r._pv_arith(self, "add", other)

    __radd__ = __add__

    def __sub__(self, other):
        return _r._pv_arith(self, "sub", other)

    def __rsub__(self, other):
        return _r._pv_arith(-self, "add", other)

    def __neg__(self):
        return _r._pv_arith(self, "mul", -1)

    def __mul__(self, other):
        return _r._pv_arith(self, "mul", other)

    __rmul__ = __mul__

    def __truediv__(self, other):
        return _r._pv_arith(self, "div", other)

    def __eq__(self, other):
        return _r._pv_arith(self, "eq", other)

    def outer(self, other):
        return _r._pd_outer(self, other)

    __or__ = outer

    def dot(self, other):
        return _r._pv_arith(self, "dot", other)

    __and__ = dot
    __rand__ = dot

    def cross(self, other):
        return _r._pv_extra(self, "cross", other)

    __xor__ = cross

    def diff(self, var, frame, var_in_dcm=True):
        return _r._vector_diff(self, var, frame, var_in_dcm)

    def express(self, otherframe, variables=False):
        return _r._vector_express(self, otherframe, None, variables)

    def dt(self, otherframe):
        return _r._vector_time(self, otherframe, 1)

    def normalize(self):
        return _r._pv_extra(self, "normalize", None)

    def to_matrix(self, reference_frame):
        return _r._pv_extra(self, "matrix", reference_frame)

    def separate(self):
        return _r._pv_separate(self)

    def applyfunc(self, f):
        return _r._pv_map(self, "applyfunc", (f,), {})

    def doit(self, **hints):
        return _r._pv_map(self, "doit", (), hints)

    def simplify(self):
        return _r._pv_map(self, "simplify", (), {})

    def subs(self, *args, **kwargs):
        return _r._pv_map(self, "subs", args, kwargs)

    def xreplace(self, rule):
        return _r._pv_map(self, "xreplace", (rule,), {})

    def _eval_evalf(self, prec):
        return _r._pv_eval(self, prec)

    def _pretty(self, printer):
        return _r._pv_pretty(self, printer)

    def _sympystr(self, printer, order=True):
        return _r._pv_format(self, printer, False, order)

    def _latex(self, printer):
        return _r._pv_format(self, printer, True, False)


_r._native_install(Vector, "PhysicsVector")


class VectorTypeError(TypeError):
    def __init__(self, other, want):
        super().__init__(_r._pv_type_error(other, want))


def _check_vector(other):
    return _r._pv_check(other)
