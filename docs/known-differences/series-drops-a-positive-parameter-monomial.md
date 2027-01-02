# `series` drops a positive-parameter monomial below the cutoff

SymPy 1.14.0 returns `O(x**2)` for `series(x**p, x, 0, 2)` when `p`
is a positive integer symbol. The assumptions allow `p=1`, where the term
is exactly `x`. As `x` tends to zero from the right, `x/x**2=1/x` is
unbounded. The rewrite to `exp(p*log(x))` establishes convergence to
zero, not the rate needed for the requested remainder.

```python
from sympy import Symbol, series

x = Symbol('x')
p = Symbol('p', integer=True, positive=True)
series(x**p, x, 0, 2)
```

In the strict dialect sympy-Bela keeps the pinned result. The correctness
paths keep exact positive-parameter monomials at zero unless the exponent
is proved at least the requested order. Indeed for a fixed finite
coefficient `a` and real exponent `p >= n`, the ratio in magnitude is
`abs(a)*abs(x)**(p-n)`, bounded for `0 < abs(x) < 1`. If the lower bound
is not known, keeping the original summand has zero error. The remainder
of an independently expanded additive term cannot absorb such a summand
without an order proof. In particular, `x**p + sin(x)` at order two keeps
both `x**p` and `x`, along with the actual remainder from sine. For a
positive integer `p`, `x**(p+1)` may be dropped at order two but not at
order three. Unsupported nested occurrences decline rather than taking
the same exponential shortcut.

The exact parameter fibers, bounded controls and sums are pinned in
`tests/py/guards/test_series_positive_parameter_order.py`.
