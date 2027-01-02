# Infinite hypergeometric sums can lose the tail after zero terms

Pinned SymPy 1.14.0 returns `-2` for `summation(n/2**n, (n, -1, oo))`.
That includes the `n = -1` term but drops the positive tail. The sum of
`n/2**n` for `n >= 0` is `2`, by differentiating the geometric series
inside its radius of convergence, so the full sum is `0`.

A hypergeometric term ratio specifies a recurrence only where it is
finite. In this example, the recurrence cannot reach the first term
after the zero at `n = 0`. sympy-Bela reads the terms through the singular
index directly and starts the tail with a new term from the summand.

```python
import sympy

n = sympy.Symbol('n', integer=True)
sympy.summation(n/2**n, (n, -1, sympy.oo))
```
