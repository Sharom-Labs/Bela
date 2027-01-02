# `count_roots` rejects a complex point

Pinned SymPy 1.14.0 fails when both corners of the rectangle are `I`:

```python
from sympy import I, Poly, Symbol
x = Symbol('x')
Poly(x**2 + 1).count_roots(I, I)
```

The closed rectangle is the singleton `{I}`. Substitution gives `I**2 + 1 = 0`,
so its count is one. sympy-Bela checks a point by exact division in the Gaussian
rationals and counts its multiplicity. A point that is not a root contributes
zero. A zero-area point has no contour to use for winding-number counting
(T0511).
