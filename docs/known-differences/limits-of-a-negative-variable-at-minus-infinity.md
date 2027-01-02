# Limits at minus infinity in a negative variable have the wrong sign

Verified on SymPy 1.14.0:

```python
from sympy import Symbol, limit, oo, sqrt
n = Symbol('n', negative=True); x = Symbol('x')
limit(sqrt(n**2 + 1)/n, n, -oo)  # 1
limit(sqrt(x**2 + 1)/x, x, -oo)  # -1
limit(sqrt(n**2 + n) + n, n, -oo)  # -oo
```

`sqrt(n**2 + 1)/n` is negative for every negative `n`, so its limit can't
be 1; it is -1. The third is `-1/2`, from `n/(sqrt(n**2 + n) - n)`. A limit
at `-oo` is taken as one at `oo` after `n -> -n`. This leaves an expression
in a variable that tends to `oo` and is still known to be negative, so that
`sqrt(n**2)` becomes `-n`. sympy-Bela continues with a variable without
assumptions.

Regression: `tests/py/series/limits/test_limit_signed_variable.py`.
