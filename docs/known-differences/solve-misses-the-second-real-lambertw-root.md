# `solve` misses the second real `LambertW` root

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Rational, Symbol, exp, solve
x = Symbol('x')
solve(x*exp(-x) - Rational(1, 10), x)   # [-LambertW(-1/10)]
solve(exp(x) - 10*x, x)                 # [-LambertW(-1/10)]
```

`exp(x) = 10*x` has two real roots, `-LambertW(-1/10) = 0.1118...` and
`-LambertW(-1/10, -1) = 3.5771...`. With `x` declared real SymPy returns both.

The Lambert solver takes the logarithm of both sides. For a symbol without
assumptions `log(exp(x))` does not simplify to `x`, so the equation is not
recognized. It is solved with an unknown right-hand side `u` instead, and the
branch -1 is dropped because it isn't known to be real for every `u`.

sympy-Bela uses `x` as the logarithm of `exp(x)`. Two numbers are equal when any of
their logarithms are, so no wrong root results from it.

Regression: `tests/py/solvers/bivariate/test_lambert_branches.py`.
