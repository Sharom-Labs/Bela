# Limits can lose exponential growth or a branch

Pinned SymPy 1.14.0 gives `1` for `limit(Ei(x)**(1/x), x, oo)`.
On the positive ray `Ei(x)` is asymptotic to `exp(x)/x`, so
`log(Ei(x))/x` tends to `1` and the power tends to `E`. sympy-Bela uses this
logarithmic growth even when the argument and exponent are composed.

The same release gives `0` for the limit of `li(x)` from below at zero.
There `li(x) = I*pi - E1(-log(-x) - I*pi)` and the `E1` term tends to
zero; Bela returns `I*pi`. At negative infinity, `zeta(x)/x` has no
limit: the functional equation gives alternating unbounded excursions
between its trivial zeros. Bela leaves such a limit unevaluated rather
than replacing the zeta factor by zero.

```python
import sympy

x = sympy.Symbol('x')
sympy.limit(sympy.Ei(x)**(1/x), x, sympy.oo)
sympy.limit(sympy.li(x), x, 0, dir='-')
sympy.limit(sympy.zeta(x)/x, x, -sympy.oo)
```
