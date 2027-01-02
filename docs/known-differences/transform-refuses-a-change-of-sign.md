# Integral.transform refuses a change of sign

Pinned SymPy 1.14.0 raises `ValueError` for a change of variables that turns the
sign around, if the new variable is a symbol without assumptions:

```python
from sympy import Integral, symbols
x, a, b, s = symbols('x a b s')
Integral(x, (x, a, b)).transform(x, -s)
# ValueError: no solution for solve(F(x) - f(u), u)
```

It solves `x = -s` with positive symbols for both, which has no solution. The
change is one-to-one. sympy-Bela solves the equation without that assumption then, and
returns `Integral(s, (s, -a, -b))`. Both integrals are `b**2/2 - a**2/2`.

Regression: `tests/py/integrals/integrals/test_transform_and_principal_value.py`.
