# Trigonometric integral limits can count the logarithm cut twice

Pinned SymPy 1.14.0 returns `EulerGamma + 2*I*pi` for
`limit(Ci(-x) - log(-x), x, 0, '-')` and for the same limit with `Chi`.
The argument `-x` is positive on that side, and both differences are
real. Each has limit `EulerGamma`: after subtracting the principal log,
the remaining Taylor series starts with the constant `EulerGamma`.

This can also change a definite integral. The imaginary part of
`integrate(log(2*x)*sinh(x), (x, -1, 0))` must be
`pi*(1 - cosh(1))`, since the principal log has imaginary part `pi` on
that interval. SymPy gives `-pi*(1 + cosh(1))` instead. sympy-Bela uses the
one-sided logarithm germ for the endpoint of the primitive, just as it
does for a standalone limit.

Reproduce the mistakes with pinned SymPy 1.14.0:

```python
import sympy

x = sympy.Symbol('x')
sympy.limit(sympy.Ci(-x) - sympy.log(-x), x, 0, dir='-')
sympy.integrate(sympy.log(2*x)*sympy.sinh(x), (x, -1, 0))
```
