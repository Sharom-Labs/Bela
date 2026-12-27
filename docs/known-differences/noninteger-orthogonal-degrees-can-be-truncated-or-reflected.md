# Noninteger orthogonal degrees can be truncated or reflected

Pinned SymPy 1.14.0 evaluates some noninteger orders of Jacobi,
Gegenbauer and associated Laguerre functions by truncating the degree to
an integer. For instance `jacobi(1/2, 1, 2, 1/3)` is about `0.81737`,
not `1`. Legendre and Hermite reflection by `(-1)**n` is a polynomial
identity for integer degree, not an analytic continuation in degree.

Bela uses the hypergeometric continuations for known finite noninteger
degrees, and keeps the original function when the normalization cannot
be decided without special handling of gamma poles.

```python
import sympy

r = sympy.Rational
sympy.jacobi(r(1, 2), 1, 2, r(1, 3))
sympy.legendre(sympy.I, -r(1, 3)).evalf()
```
