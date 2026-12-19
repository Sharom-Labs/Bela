# `radsimp` can introduce an undefined point by multiplying by a zero conjugate

With pinned SymPy 1.14.0:

```python
from sympy import Rational, Symbol, nan, radsimp, sqrt
x = Symbol('x', real=True)
y = Symbol('y', positive=True)
expr = 1/(x + sqrt(y))
point = {x: 2, y: 4}
assert expr.subs(point) == Rational(1, 4)
assert radsimp(expr).subs(point) is nan
```

The rewritten form `(x - sqrt(y))/(x**2 - y)` is equal off the
conjugate zero set. At the witness its denominator is exactly zero,
whereas the input denominator is exactly 4. SymPy's docstring warns of
this specialization hazard; no symbol assumption in this example
excludes it. bela guards the two-term reciprocal with a real symbol
and a square root of a positive symbol (including nonzero rational
coefficients). It uses the original expression where the new denominator
vanishes and the rationalized expression elsewhere. At an original pole,
the result still has the same singularity. `symbolic=False` is unchanged.
