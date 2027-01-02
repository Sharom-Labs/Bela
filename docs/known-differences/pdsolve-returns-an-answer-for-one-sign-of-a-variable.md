# pdsolve returns an answer that holds for one sign of a variable

Verified on SymPy 1.14.0:

```python
from sympy import *
x, y = symbols('x y')
u = Function('u')
pdsolve(y*u(x, y).diff(x) - x*u(x, y).diff(y) - u(x, y))
# Eq(u(x, y), Piecewise(
#     (F(x**2 + y**2)*exp(I*acosh(x/sqrt(x**2 + y**2))), Abs(x**2/(x**2 + y**2)) > 1),
#     (F(x**2 + y**2)*exp(-asin(x/sqrt(x**2 + y**2))), True)))
```

For real `x` and `y` the second branch applies, and its exponent has the wrong
sign for `y > 0`. sympy-Bela puts each answer into the equation at points where the
variables have either sign, and returns `F(x**2 + y**2)*exp(atan(x/y))`.

Regression: `tests/py/solvers/pde/test_first_order.py`.
