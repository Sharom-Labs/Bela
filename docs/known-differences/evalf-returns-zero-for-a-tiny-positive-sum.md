# `evalf` returns zero for a tiny positive sum

On SymPy 1.14.0:

```python
from sympy import Rational, Sum, Symbol, log, oo

k = Symbol('k', integer=True, positive=True)
print(Sum(Rational(1, 10**20)/(k*log(k)**2), (k, 2, oo)).evalf(8))  # 0
```

All terms are positive. The integral test gives the sum a strict lower
bound of `10**-20/log(2)` and an upper bound larger by only its first
term. Its value is about `2.10974280123689e-20` (the unscaled series is
OEIS A115563). An absolute cutoff must not discard terms solely because
all of them are smaller than the requested tolerance.

sympy-Bela estimates the tail of the unscaled sum first and applies the scale
afterward. `tests/py/core/evalf/test_evalf_slow_sum_tail.py` checks this
with powers of ten against the unscaled reference.
