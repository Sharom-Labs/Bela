# Bessel limits apply a fixed-order expansion to a growing order

Verified on SymPy 1.14.0:

```python
from sympy import Symbol, besselk, limit, oo
x = Symbol('x')
limit(besselk(x**2, x), x, oo)  # 0
```

The real integral for `K_nu(u)` is the integral on `t >= 0` of
`exp(-u*cosh(t))*cosh(nu*t)`. Its portion on `[1, 2]` is at least
`exp(nu - u*cosh(2))/2`, which tends to positive infinity for `nu=x**2`,
`u=x`. The fixed-order expansion is not uniform in `nu`.

For `I_nu(u)`, the defining positive series is bounded above by
`(u/2)**nu * exp(u**2/(4*(nu+1))) / gamma(nu+1)`. This tends to zero
when the positive order grows faster than the positive argument; the
same bound applies to the absolute value of `J_nu(u)`.

Regression: `tests/py/series/limits/test_limit_function_arguments.py::test_limit_of_growing_bessel_order_and_argument`.
