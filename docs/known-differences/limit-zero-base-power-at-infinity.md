# A zero-base power limit introduces `log(0)`

For a real approach to positive infinity, `limit(0**x, x, oo)` is zero:
`0**x` is defined and identically zero for every positive real `x`. The
pinned implementation instead returns `exp(Limit(zoo*x, x, oo, dir='-'))`.
Rewriting the power as `exp(x*log(0))` is not valid.

sympy-Bela returns zero when the exponent is affine and is provably eventually
positive on the real approach ray. For example, the exponent `-2*x - 3` is
positive eventually as `x` tends to negative infinity:

```python
from sympy import S, Symbol, limit, oo

x = Symbol("x")
limit(S.Zero**(-2*x - 3), x, -oo)
```

This shortcut does not apply when the slope is unknown or the exponent is eventually
negative. In particular, it does not replace the `0**0 = 1` specialization
of a symbolic slope with zero.

Regression: `tests/py/series/limits/test_shared_limit_power.py` exercises
both `limit` and `Limit.doit`.
