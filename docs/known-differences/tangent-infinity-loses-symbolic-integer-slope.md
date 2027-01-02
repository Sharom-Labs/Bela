# Tangent limit at infinity loses a symbolic integer slope

Pinned SymPy 1.14.0 returns a formula containing `tan(zoo*k)` in this
example, instead of preserving the distinction between slopes:

```python
from sympy import Symbol, limit, oo, tan

x = Symbol('x')
k = Symbol('k', integer=True)
result = limit(2 + tan(k*x), x, -oo)
assert result.subs(k, 0).doit() == 2
```

At `k=0` the input is exactly `2` for all finite `x`. At `k=1`, the
sequences `x=-n*pi` and `x=-n*pi+pi/4` give `2` and `3`, respectively,
so there is no limit. Replacing `2` with another finite constant changes
neither distinction.

Seed 883 reproduced the same issue in historical case `:1396`, with
the offset `Min(0, cos(q))` for rational `q`. At `q=0` the offset is zero.
Both sympy-Bela interfaces now preserve the unevaluated limit until the slope
is specified. The [regression](../../tests/py/series/limits/test_oscillatory_unit_circle.py)
checks both infinities and both slope specializations.
