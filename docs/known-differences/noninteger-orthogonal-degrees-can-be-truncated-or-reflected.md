# Noninteger orthogonal degrees can be truncated or reflected

Pinned SymPy 1.14.0 evaluates some noninteger orders of Jacobi,
Gegenbauer and associated Laguerre functions by truncating the degree to
an integer. For instance `jacobi(1/2, 1, 2, 1/3)` is about `0.81737`,
not `1`. Reflection of the argument using `(-1)**n` is a polynomial identity for
integer degree, not an analytic continuation in degree. It can give a
wrong value for Legendre, Hermite, Jacobi, Gegenbauer and Chebyshev U.

sympy-Bela leaves degrees known not to be integers for the numerical
continuation, without truncation or reflection. For a symbolic degree about
which nothing is known it uses the forms of the polynomial, as SymPy does.
Associated Laguerre additionally has a symbolic continuation when the
gamma normalization is regular.

```python
import sympy

r = sympy.Rational
sympy.jacobi(r(1, 2), 1, 2, r(1, 3))
sympy.legendre(sympy.I, -r(1, 3)).evalf()
```
