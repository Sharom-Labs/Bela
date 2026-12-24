# Hyperbolic functions of acoth have the wrong sign on its cut

Verified on SymPy 1.14.0:

```python
from sympy import N, Rational, acoth, cosh, sinh, sqrt, symbols

x = symbols("x")
at = -Rational(1, 2)
assert sinh(acoth(x)) == 1 / (sqrt(x - 1) * sqrt(x + 1))
assert abs(N(sinh(acoth(x)).subs(x, at)) + N(sinh(acoth(at)))) < 1e-10
assert abs(N(cosh(acoth(x)).subs(x, at)) + N(cosh(acoth(at)))) < 1e-10
```

`acoth(x)` is `atanh(1/x)`, an odd function, but the product of the two roots
isn't odd on its cut from -1 to 1. With `sinh(acoth(x)) = 1/(x*sqrt(1 - 1/x**2))`
and `cosh(acoth(x)) = 1/sqrt(1 - 1/x**2)` the values are right on the cut too.

Regression: `tests/py/calculus/test_branch_cuts_and_poles.py::test_hyperbolic_functions_of_acoth`.
