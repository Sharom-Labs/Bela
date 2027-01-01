# Series of imaginary powers use real orders

On the positive real ray, a term `x**a` has magnitude `x**re(a)`.
The exponent can be complex without invalidating the asymptotic order.
For example, `x**I` by itself is its own exact expansion; no comparison
of `I` with a real truncation order is needed.

```python
from sympy import I, Symbol, series

x = Symbol("x", positive=True)
series(x**I, x, 0, 2)
series((x + x**2)**I, x, 0, 2)
```

Pinned SymPy 1.14 raises `PoleError` on the first input, and misses
the linear correction in the second. On the positive ray,
`(x + x**2)**I = x**I * exp(I*log(1 + x))`. Expanding the regular
factor gives `x**I * (1 + I*x) + O(x**2)` since `abs(x**I) = 1`.
