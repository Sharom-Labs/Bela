# Formal Puiseux coefficients can keep the unshifted variable

Pinned SymPy 1.14.0 puts `sqrt(x)*(x - 1)` in the cubic truncation of
`fps(acosh(x), x, 1)`. Its coefficient sequence contains the square root
of the local variable. The leading terms, with `t = x - 1 > 0`, are
`sqrt(2)*sqrt(t)*(1 - t/12 + 3*t**2/160)`.

sympy-Bela transforms both coefficient and monomial sequences back to the
requested variable, preserving fractional powers of the local coordinate.

```python
import sympy

x = sympy.Symbol('x')
sympy.fps(sympy.acosh(x), x, 1).truncate(3)
```
