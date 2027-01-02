# Definite integrals raise a TypeError at complex parameter values

Verified on SymPy 1.14.0:

```python
from sympy import *
x, a = symbols('x a')
F = integrate(1/sqrt(x**2 + a), (x, 1, 2))
F.args[0].cond              # (a > -oo) & (a < oo) & Ne(a, 0)
F.subs(a, 2 + I)            # TypeError: Invalid comparison of non-real 2 + I
```

The antiderivative has the condition `Ne(a, 0)`. SymPy solves conditions on a
single parameter over the real numbers, although nothing says that `a` is real.
The formula also holds for complex `a`, where the comparison with `oo` is an
error.

sympy-Bela solves such a condition only if the parameter is real, or if an inequality
or an end of the interval implies it, and otherwise keeps `Ne(a, 0)`. Fourier
coefficients have the shorter condition, too.

Regression: `tests/py/integrals/integrals/test_parameter_conditions.py`.
