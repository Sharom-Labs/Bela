# collect turns a complex exponential into the wrong square root

Verified on SymPy 1.14.0:

```python
from sympy import *
x, y = symbols('x y')
collect(x*exp(I*y/2) + x**2, x)   # x**2 + x*sqrt(exp(I*y))
```

At `y = 2*pi` the input is `x**2 - x` and the result is `x**2 + x`.
`collect` reads `exp(I*y/2)` as the power 1/2 of `exp(I*y)` and writes back
that principal root. Residues are found through a series that uses
`collect`, so `inverse_laplace_transform(1/(2*s**2 + 3)**2, s, t)` had the
wrong sign over half of its period. sympy-Bela keeps the exponent inside the
exponential.

Regression: `tests/py/simplify/test_collect_exponential.py`.
