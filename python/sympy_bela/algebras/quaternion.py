"""Quaternions, as SymPy's ``sympy.algebras.quaternion``.

``Quaternion`` is an expression node (an instance of a user class to the
Rust core) whose arguments are its four components. Its algebra is the
Rust port in ``bela_core::algebras::quaternion``: a quaternion crosses
over as ``(args, real_field, norm)``, and this module only checks the
arguments, converts and builds the results.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Add, Expr, sympify
from sympy_bela.core.logic import fuzzy_not as fuzzy_not  # noqa: PLC0414
from sympy_bela.core.logic import fuzzy_or as fuzzy_or  # noqa: PLC0414
from sympy_bela.core.relational import is_eq as is_eq  # noqa: PLC0414
from sympy_bela.core.singleton import S as S  # noqa: PLC0414
from sympy_bela.core.sympify import _sympify
from sympy_bela.functions.elementary.complexes import conjugate as conjugate  # noqa: PLC0414
from sympy_bela.functions.elementary.complexes import im as im  # noqa: PLC0414
from sympy_bela.functions.elementary.complexes import re as re  # noqa: PLC0414
from sympy_bela.functions.elementary.exponential import exp as exp  # noqa: PLC0414
from sympy_bela.functions.elementary.exponential import log as ln  # noqa: F401
from sympy_bela.functions.elementary.miscellaneous import sqrt as sqrt  # noqa: PLC0414 - live globals read by shared kernels
from sympy_bela.functions.elementary.trigonometric import acos as acos  # noqa: PLC0414
from sympy_bela.functions.elementary.trigonometric import asin as asin  # noqa: PLC0414
from sympy_bela.functions.elementary.trigonometric import atan2 as atan2  # noqa: PLC0414 - live globals read by shared kernels
from sympy_bela.functions.elementary.trigonometric import cos as cos  # noqa: PLC0414
from sympy_bela.functions.elementary.trigonometric import sin as sin  # noqa: PLC0414
from sympy_bela.functions.elementary.trigonometric import sinc as sinc  # noqa: PLC0414
from sympy_bela.integrals import integrate as integrate  # noqa: PLC0414
from sympy_bela.matrices import Matrix as Matrix  # noqa: PLC0414 - live globals read by shared kernels
from sympy_bela.ntheory import as_int as as_int  # noqa: PLC0414
from sympy_bela.simplify.trigsimp import trigsimp as trigsimp  # noqa: PLC0414 - live globals read by shared kernels

_quat_check = _r._native_function("_slim_lv1_quat_check", sys.modules[__name__])
_quat_add = _r._native_function("_slim_lv1_quat_add", sys.modules[__name__])
_quat_unary = _r._native_function("_slim_lv1_quat_unary", sys.modules[__name__])
_quat_pow_cos_sin = _r._native_function(
    "_slim_lv1_quat_pow_cos_sin", sys.modules[__name__]
)
_quat_from_rotation_matrix = _r._native_function(
    "_slim_lv1_quat_from_rotation_matrix", sys.modules[__name__]
)
_quat_rotate_point = _r._native_function(
    "_slim_lv1_quat_rotate_point", sys.modules[__name__]
)


def _operand(x):
    return x._data() if isinstance(x, Quaternion) else x


def _sympify_seq(v):
    return [sympify(i) for i in v]


class Quaternion(Expr):
    """A quaternion ``a + b*i + c*j + d*k``, as SymPy's ``Quaternion``.

    With ``real_field`` (the default), a complex scalar operand ``z`` is
    taken as the quaternion ``re(z) + im(z)*i``. ``norm`` fixes the norm
    (for a quaternion known to be a unit one, say).
    """

    # As in SymPy, real_field and the norm are each object's own attributes
    # (its `__dict__`), outside the arguments: two quaternions with the same
    # components are equal and hash alike, but keep their own norms
    # (`Layout::BasicBacked`). The core keeps an object's `__dict__` with its
    # node, so an object it rebuilds has the latest one's attributes.
    _op_priority = 11.0
    is_commutative = False

    def __new__(cls, a=0, b=0, c=0, d=0, real_field=True, norm=None):
        a, b, c, d = map(sympify, (a, b, c, d))
        if any(i.is_commutative is False for i in [a, b, c, d]):
            raise ValueError("arguments have to be commutative")
        obj = super().__new__(cls, a, b, c, d)
        obj._real_field = real_field
        obj.set_norm(norm)
        return obj

    @classmethod
    def _from(cls, r):
        """A Rust result with optional explicit ``real_field`` metadata."""
        obj = Expr.__new__(cls, *r[:4])
        obj._real_field = r[5] if len(r) > 5 else True
        obj._norm = r[4]
        return obj

    def _data(self):
        return (self.args, self._real_field, self._norm)

    def __getattr__(self, name):
        # Only reached for a node the core made with no object before (no
        # `__dict__` entries): SymPy's constructor defaults.
        if name == "_real_field":
            return True
        if name == "_norm":
            return None
        raise AttributeError(
            f"'{type(self).__name__}' object has no attribute '{name}'"
        )

    @property
    def a(self):
        return self.args[0]

    @property
    def b(self):
        return self.args[1]

    @property
    def c(self):
        return self.args[2]

    @property
    def d(self):
        return self.args[3]

    @property
    def real_field(self):
        return self._real_field

    @property
    def product_matrix_left(self):
        """The matrix of left multiplication by ``self``."""
        from sympy_bela.matrices import Matrix

        a, b, c, d = self.args
        return Matrix([[a, -b, -c, -d], [b, a, -d, c], [c, d, a, -b], [d, -c, b, a]])

    @property
    def product_matrix_right(self):
        """The matrix of right multiplication by ``self``."""
        from sympy_bela.matrices import Matrix

        a, b, c, d = self.args
        return Matrix([[a, -b, -c, -d], [b, a, d, -c], [c, -d, a, b], [d, c, -b, a]])

    # -- rotations -----------------------------------------------------------

    @classmethod
    def from_rotation_matrix(cls, M):
        """The quaternion of the rotation matrix ``M``."""
        det = M.det()
        entries = [M[i, j] for i in range(3) for j in range(3)]
        return Quaternion._from(_quat_from_rotation_matrix(entries, det))

    @staticmethod
    def rotate_point(pin, r):
        """``pin`` rotated by ``r``: a quaternion or ``(vector, angle)``."""
        pin = _sympify_seq((pin[0], pin[1], pin[2]))
        if isinstance(r, tuple):
            vector, angle = r[0], r[1]
            return _quat_rotate_point(
                pin, vector=_sympify_seq(vector), angle=sympify(angle)
            )
        return _quat_rotate_point(pin, q=r._data())

    # -- arithmetic ------------------------------------------------------------

    def __add__(self, other):
        return self.add(other)

    def __radd__(self, other):
        return self.add(other)

    def __sub__(self, other):
        other = sympify(other)
        return Quaternion._from(_quat_add("sub", self._data(), _operand(other)))

    def __rsub__(self, other):
        # Expr.__rsub__
        return Add(sympify(other), -self)

    def __mul__(self, other):
        return self._generic_mul(self, _sympify(other))

    def __rmul__(self, other):
        return self._generic_mul(_sympify(other), self)

    def __pow__(self, p):
        return self.pow(p)

    def __neg__(self):
        return Quaternion._from(_quat_add("neg", self._data(), None))

    def __truediv__(self, other):
        return self * sympify(other) ** -1

    def __rtruediv__(self, other):
        return sympify(other) * self**-1

    def _eval_Integral(self, *args):
        return self.integrate(*args)

    def _eval_subs(self, *args):
        elements = [i.subs(*args) for i in self.args]
        norm = self._norm
        if norm is not None:
            norm = norm.subs(*args)
        _quat_check(elements, norm)
        return Quaternion(*elements, norm=norm)

    def _eval_evalf(self, prec):
        nprec = _r._prec_to_dps(prec)
        return Quaternion(*[arg.evalf(n=nprec) for arg in self.args])

    def pow_cos_sin(self, p):
        """``self**p`` in the polar form ``norm**p*(cos(p*t) + u*sin(p*t))``."""
        return Quaternion._from(_quat_pow_cos_sin(self._data(), sympify(p)))

    # -- parts and tests ---------------------------------------------------------

    def index_vector(self):
        """``self.norm() * self.axis()``."""
        return Quaternion._from(_quat_unary("index_vector", self._data()))


_r._native_install(Quaternion, "Quaternion")

_check_norm = _r._native_function("_check_norm", sys.modules[__name__])
_is_extrinsic = _r._native_function("_is_extrinsic", sys.modules[__name__])
