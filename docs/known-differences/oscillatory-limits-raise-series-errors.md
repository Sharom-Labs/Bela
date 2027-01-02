# Oscillatory limits raise series errors

SymPy 1.14.0 reports a missing `cdir` argument for `limit(x**sin(x), x, oo)`,
`limit((x+1)**cos(x), x, oo)` and `limit(x**cos(x), x, oo)` (with positive `x`
in the last example). With the signature corrected, the failure is an
unsupported series expansion of `AccumulationBounds`. Neither exception
says whether the original limit exists. The internal expansion likewise
cannot decide `limit(log(x)*cos(x), x, oo)`.

```python
from sympy import Symbol, cos, limit, log, oo, sin

x = Symbol("x")
limit(x**sin(x), x, oo)
limit((x + 1)**cos(x), x, oo)
limit(log(x)*cos(x), x, oo)
```

In the three power limits, the exponent equals 1 and −1 on two unbounded
sequences of extrema. The base grows without bound on both, so the values
tend to infinity and zero, respectively. For the logarithmic product,
cosine extrema give positive and negative infinity. None has a limit.
sympy-Bela keeps the original `Limit` unevaluated instead of leaking an internal
series error or returning a value.

The same holds for every limit that ends in such an error, or in the
`AttributeError` that SymPy raises when it can't decide a relational:
`limit(x**sin(x), x, -oo)` and `limit(sin(-x)**exp(sin(1/x)), x, 0)`.
