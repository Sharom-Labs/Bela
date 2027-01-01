# diophantine permutes points into ones that are no solutions

Verified on SymPy 1.14.0:

```python
from sympy import symbols
from sympy.solvers.diophantine import diophantine

x, y = symbols("x y", integer=True)
equation = x**2 + y**2 + 3 * x - 5
found = diophantine(equation, permute=True)
assert (4, 1) in found
assert equation.subs({x: 4, y: 1}) == 24
```

`permute=True` adds the points with other signs and with exchanged coordinates.
This equation isn't symmetric in `x` and `y` or in the sign of `x`, so four of the
eight points don't solve it. Only points that solve the equation are added here.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
