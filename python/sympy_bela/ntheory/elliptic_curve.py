"""SymPy's ``sympy.ntheory.elliptic_curve``: Weierstrass curves
``y**2 + a1*x*y + a3*y = x**3 + a2*x**2 + a4*x + a6`` over the rationals or
a prime field, and the group law on their points. The curve arithmetic,
point orders and torsion points run in Rust (``EllipticCurveCore``); these
classes hold SymPy's domain elements."""

from __future__ import annotations

from fractions import Fraction

import sympy_bela._sympy_bela as _r
from sympy_bela.ntheory._util import as_int

__all__ = ["EllipticCurve", "EllipticCurvePoint"]


class _GF:
    """An element of the prime field of ``p`` elements."""

    __slots__ = ("p", "v")

    def __init__(self, v, p):
        self.p = p
        self.v = int(v) % p

    def _o(self, other):
        return other.v if isinstance(other, _GF) else int(other) % self.p

    def __add__(self, o):
        return _GF(self.v + self._o(o), self.p)

    __radd__ = __add__

    def __sub__(self, o):
        return _GF(self.v - self._o(o), self.p)

    def __rsub__(self, o):
        return _GF(self._o(o) - self.v, self.p)

    def __mul__(self, o):
        return _GF(self.v * self._o(o), self.p)

    __rmul__ = __mul__

    def __truediv__(self, o):
        return _GF(self.v * pow(self._o(o), -1, self.p), self.p)

    def __rtruediv__(self, o):
        return _GF(self._o(o) * pow(self.v, -1, self.p), self.p)

    def __pow__(self, e):
        return _GF(pow(self.v, int(e), self.p), self.p)

    def __neg__(self):
        return _GF(-self.v, self.p)

    def __eq__(self, o):
        try:
            return self.v == self._o(o)
        except (TypeError, ValueError):
            return NotImplemented

    def __hash__(self):
        return hash(self.v)

    def __int__(self):
        return self.v

    def __lt__(self, o):
        return self.v < self._o(o)

    def __repr__(self):
        return f"{self.v} mod {self.p}"


class _Domain:
    def __init__(self, p=0):
        self.p = p

    def convert(self, x):
        if self.p:
            if isinstance(x, _GF):
                return _GF(x.v, self.p)
            return _GF(as_int(x, strict=False), self.p)
        if isinstance(x, Fraction):
            return x
        try:
            return Fraction(int(x.p), int(x.q))
        except AttributeError:
            return Fraction(x)

    def characteristic(self):
        return self.p

    def element(self, q):
        """The element of a core ``(numerator, denominator)`` pair."""
        if self.p:
            return _GF(q[0], self.p)
        return Fraction(int(q[0]), int(q[1]))

    def to_sympy(self, x):
        from sympy_bela.core import Integer, Rational

        if self.p:
            # FF(p) elements convert to their symmetric representative
            v = int(x)
            return Integer(v - self.p if v > self.p // 2 else v)
        return Rational(x.numerator, x.denominator)

    def __eq__(self, other):
        return isinstance(other, _Domain) and self.p == other.p

    def __hash__(self):
        return hash(self.p)


QQ = _Domain(0)


def _pair(x):
    """A field element as the ``(numerator, denominator)`` the core takes."""
    if isinstance(x, _GF):
        return (x.v, 1)
    return (x.numerator, x.denominator)


class EllipticCurve:
    """The curve ``y**2 + a1*x*y + a3*y = x**3 + a2*x**2 + a4*x + a6`` over
    the rationals (``modulus=0``) or ``GF(modulus)``."""

    def __init__(self, a4, a6, a1=0, a2=0, a3=0, modulus=0):
        domain = QQ if modulus == 0 else _Domain(as_int(modulus))
        a1, a2, a3, a4, a6 = map(domain.convert, (a1, a2, a3, a4, a6))
        self._domain = domain
        self.modulus = modulus
        self._core = _r.EllipticCurveCore(
            *map(_pair, (a1, a2, a3, a4, a6)), domain.characteristic()
        )
        self._a1, self._a2, self._a3, self._a4, self._a6 = a1, a2, a3, a4, a6
        self._rank = 0 if modulus else None

    def _el(self, q):
        """The domain element of a core ``(numerator, denominator)``."""
        return self._domain.element(q)

    def _point(self, pt):
        """A point the core computed (on the curve by construction)."""
        p = EllipticCurvePoint.__new__(EllipticCurvePoint)
        p.x, p.y, p.z = map(self._el, pt)
        p._curve = self
        p._domain = self._domain
        return p

    def _call(self, name, *args):
        """A core method; a refused division raises as the domain does
        (``Fraction`` division by zero carries the dividend)."""
        try:
            return getattr(self._core, name)(*args)
        except ZeroDivisionError as e:
            if e.args and isinstance(e.args[0], tuple):
                return Fraction(*e.args[0]) / Fraction(0)
            raise

    @property
    def _poly(self):
        from sympy_bela.core import symbols
        from sympy_bela.polys import Poly

        x, y, z = symbols("x y z")
        t = self._domain.to_sympy
        expr = (
            y**2 * z
            + t(self._a1) * x * y * z
            + t(self._a3) * y * z**2
            - x**3
            - t(self._a2) * x**2 * z
            - t(self._a4) * x * z**2
            - t(self._a6) * z**3
        )
        return Poly(expr, x, y, z)

    def __call__(self, x, y, z=1):
        return EllipticCurvePoint(x, y, z, self)

    def __contains__(self, point):
        if isinstance(point, EllipticCurvePoint):
            x1, y1, z1 = point.x, point.y, point.z
        elif isinstance(point, (tuple, list)):
            z1 = 1 if len(point) == 2 else point[2]
            x1, y1 = point[:2]
        else:
            raise ValueError("Invalid point.")  # noqa: TRY004 (SymPy's error)
        if self.characteristic == 0 and z1 == 0:
            return True
        c = self._domain.convert
        return self._core.contains((_pair(c(x1)), _pair(c(y1)), _pair(c(z1))))

    def __repr__(self):
        return repr(self._poly)

    def minimal(self):
        """The minimal Weierstrass form ``y**2 = x**3 + a*x + b``."""
        m = self._call("minimal")
        if m is None:
            return self
        t = self._domain.to_sympy
        a4, a6, a2 = (t(self._el(q)) for q in m)
        return EllipticCurve(a4, a6, a2=a2, modulus=self.modulus)

    def _ys(self, x):
        """The ``y`` on the curve at ``x``, over ``GF(p)``."""
        return [int(y) for y in self._core.ys(int(self._domain.convert(x)))]

    def points(self):
        """All the affine points, over a finite field."""
        if self.characteristic >= 1:
            return {(int(x), int(y)) for x, y in self._core.points()}
        raise ValueError("Infinitely many points")

    def points_x(self, x):
        """The points with abscissa ``x``."""
        if self._domain == QQ:
            from sympy_bela.functions.elementary.miscellaneous import sqrt

            x = self._domain.convert(x)
            b, c = map(self._el, self._core.y_quadratic(_pair(x)))
            t = self._domain.to_sympy
            d = t(b * b - 4 * c)
            ys = {(-t(b) - sqrt(d)) / 2, (-t(b) + sqrt(d)) / 2}
            return [(t(x), y) for y in ys]
        return [(x, y) for y in self._ys(x)]

    def torsion_points(self):
        """The torsion points (the identity first), over the rationals."""
        if self.characteristic > 0:
            raise ValueError("No torsion point for Finite Field.")
        return [self._point(p) for p in self._call("torsion_points")]

    @property
    def characteristic(self):
        return self._domain.characteristic()

    @property
    def discriminant(self):
        return int(self._core.discriminant())

    @property
    def is_singular(self):
        return self.discriminant == 0

    @property
    def j_invariant(self):
        return self._domain.to_sympy(self._el(self._call("j_invariant")))

    @property
    def order(self):
        if self.characteristic == 0:
            raise NotImplementedError("Still not implemented")
        return self._call("count")

    @property
    def rank(self):
        if self._rank is not None:
            return self._rank
        raise NotImplementedError("Still not implemented")


class EllipticCurvePoint:
    """A point of an :class:`EllipticCurve`, in projective coordinates."""

    def __init__(self, x, y, z, curve):
        dom = curve._domain.convert
        self.x = dom(x)
        self.y = dom(y)
        self.z = dom(z)
        self._curve = curve
        self._domain = curve._domain
        if not self._curve.__contains__(self):
            raise ValueError("The curve does not contain this point")

    def _pt(self):
        return (_pair(self.x), _pair(self.y), _pair(self.z))

    def __add__(self, p):
        if self.z == 0:
            return p
        if p.z == 0:
            return self
        c = self._curve
        return c._point(c._call("add", self._pt(), p._pt()))

    def __lt__(self, other):
        return (self.x, self.y, self.z) < (other.x, other.y, other.z)

    def __mul__(self, n):
        n = as_int(n)
        if n < 0:
            return -self * -n
        c = self._curve
        return c._point(c._call("mul", self._pt(), n))

    def __rmul__(self, n):
        return self * n

    def __neg__(self):
        c = self._curve
        return EllipticCurvePoint(*map(c._el, c._core.neg(self._pt())), c)

    def __repr__(self):
        if self.z == 0:
            return "O"
        dom = self._domain
        return f"({dom.to_sympy(self.x)}, {dom.to_sympy(self.y)})"

    def __sub__(self, other):
        return self.__add__(-other)


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(EllipticCurvePoint, "EllipticCurvePoint")
