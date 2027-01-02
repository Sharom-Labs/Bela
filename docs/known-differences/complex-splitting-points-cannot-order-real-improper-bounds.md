# Complex splitting points cannot order real improper bounds

Pinned SymPy 1.14.0 raises `TypeError` when integrating
`1/(x + I)**2` from `1` to `oo`: the Meijer reduction tries to order an
off-axis zero with the real endpoint. sympy-Bela discards that candidate split
and lets the remaining methods proceed. The integral is `(1 - I)/2`,
by the primitive `-1/(x + I)`. The same exclusion applies to shifted
complex poles in damped and divergent integrals.

```python
import sympy

x = sympy.Symbol('x')
sympy.integrate(1/(x + sympy.I)**2, (x, 1, sympy.oo))
```
