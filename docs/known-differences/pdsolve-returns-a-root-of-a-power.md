# pdsolve returns a root of a power for a variable

Verified on SymPy 1.14.0:

```python
from sympy import *
x, y = symbols('x y')
u = Function('u')
pdsolve(y**2*u(x, y).diff(x) + x*u(x, y).diff(y) - x*(u(x, y) - 2*y))
# Eq(u(x, y), F(-x**2/2 + y**3/3)*exp((y**3)**(1/3)) + 2*(y**3)**(1/3) + 2)
```

`(y**3)**(1/3)` is `y` for `y > 0` only, and the result is no solution for
`y < 0`. It comes from solving `eta = y**3/3 - x**2/2` for `y` and substituting
`eta` again. sympy-Bela puts `y` back.

Regression: `tests/py/solvers/test_pde_characteristic_roots.py`.
