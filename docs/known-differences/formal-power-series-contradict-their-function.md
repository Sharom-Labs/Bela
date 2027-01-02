# Formal power series contradict their function

Verified on SymPy 1.14.0:

```python
from sympy import *
x, a, b = symbols('x a b')
fps(1/(1 - x - x**2), x).truncate(4)          # 1 + x + x**2 + x**3 + O(x**4)
fps(sin(x)**3, x).truncate(6)                 # -8*I*C1*x**3/3 + 4*I*C1*x**5/3 + O(x**6)
fps(exp(-1/x**2), x).truncate(4)              # O(x**4)
fps(a*exp(x) + b*sin(x), x).truncate(6)
# x*(a + b) + a + a*x**2/2 + a*x**4/24 + a*x**5/60 + O(x**6)
```

- `1/(1 - x - x**2)` is `1 + x + 2*x**2 + 3*x**3 + ...`. SymPy uses the
  series of a linear factor for an irreducible quadratic one, and drops
  `x**2`.
- `sin(x)**3` is `x**3 - x**5/2 + ...`. SymPy gives the recurrence fewer
  initial values than its order, and returns the undetermined constant.
- `exp(-1/x**2)` has only zero coefficients at 0, but isn't 0.
- The series of a sum multiplies every term by the symbolic factor of the
  first one, here `a` for `b`. Powers such as `x**(n - 2)` and `x**n` in
  one sum are mixed up in the same way.

sympy-Bela corrects these four causes. It also compares the first terms of a
series with the function at a tiny `x`, and tries another method, or
returns the function itself, when they disagree. At infinity, where the
series is asymptotic, the series of `exp(x)` at `-oo` stays 0.

A rational function that is finite at 0 has a series from its partial fractions,
where SymPy often returns the function itself: `fps(1/(x**2 + 2*x + 5)**2)` has
Gegenbauer polynomials as coefficients, and `fps(1/(1 - x - x**3))` a `RootSum`.
A factor of degree five or more whose roots have no closed form still leaves the
function unchanged.

Regression: `tests/py/series/test_formal_agreement.py`.
