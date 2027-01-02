# Integrals from infinity down raise a TypeError

Verified on SymPy 1.14.0:

```python
from sympy import *
x = symbols('x')
integrate(1/(x*log(x)**2), (x, 2, oo))   # 1/log(2)
integrate(1/(x*log(x)**2), (x, oo, 2))   # TypeError: 'NoneType' object is not subscriptable
```

For a lower limit `oo` the Meijer G method turns the limits around and negates
the first part of the result, also when it has no result.

sympy-Bela goes on to the next method and gives `-1/log(2)`.

Regression: `tests/py/integrals/test_symbolic_limits.py`.
