# A scaled Gaussian-tail limit recurses before cancelling the exponential

Verified on SymPy 1.14.0:

```python
from sympy import Symbol, erf, exp, limit, oo, sqrt
x = Symbol('x')
limit(exp(x)*(erf(sqrt(x)) - 1), x, oo)  # RecursionError
```

For positive real `u`, `erf(u) - 1 = -erfc(u)`. Bounding the tail
integral by inserting the factor `t/u >= 1` yields
`exp(u**2)*erfc(u) <= 1/(sqrt(pi)*u)`. Thus the limit is zero.
sympy-Bela preserves the complementary error function before taking this limit.

Regression: `tests/py/series/limits/test_limit_function_arguments.py::test_limit_of_exponentially_scaled_gaussian_tail`.
