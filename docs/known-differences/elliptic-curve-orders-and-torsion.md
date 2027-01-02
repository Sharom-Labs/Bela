# Orders and torsion points of elliptic curves

SymPy 1.14.0 has these errors for elliptic curves:

- `EllipticCurve(-3, 3)(1, 1).order()` is 3, although three times the point is
  `(13/9, -35/27)`. Only the `y` coordinate of `2*P` is compared with that of `-P`.
  The point has infinite order.
- `y = 0` is taken for order 2, which holds only if `a1` and `a3` are 0, so
  `EllipticCurve(-1, 0, a3=1).torsion_points()` has three points too many, and
  `EllipticCurve(-10, -20, a2=-1, a3=1).torsion_points()` misses the points of
  order 5.
- `order` of a curve over a finite field doesn't count the point at infinity:
  it is 19 for `EllipticCurve(1, 0, modulus=19)`, whose group has 20 elements.

sympy-Bela adds a point until the sum is the point at infinity, applies the theorem of
Nagell and Lutz to the short Weierstrass form, and counts the point at infinity.
