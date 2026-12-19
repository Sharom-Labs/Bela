# A one-sided power limit loses its phase on the negative ray

Verified on SymPy 1.14.0:

```python
from sympy import Symbol, limit
x = Symbol('x')
limit(x**(1/x), x, 0, dir='-')  # oo
```

On the principal branch, writing `x=-t` for positive `t` gives
`exp(-log(t)/t) * exp(-I*pi/t)`. The modulus diverges, but the phase has
no limit: the sequences `t=1/(2*n)` and `t=1/(2*n+1)` point in opposite
directions. The limit in the extended complex plane is `zoo`, not `oo`.
The right-hand limit remains zero.

Regression: `tests/py/series/limits/test_shared_limit_power.py::test_negative_ray_power_with_diverging_phase`.
