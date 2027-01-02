# `solve` keeps false solutions of inverted systems

SymPy 1.14.0 inverts each equation of a system before it solves it: `sqrt(x + y) = -2`
becomes `x + y = 4`. If all equations are linear after that, it doesn't put the
solution into the equations that were given:

```python
from sympy import *
x, y = symbols('x y')
solve([sqrt(x + y) + 2, x - y], [x, y])   # SymPy: {x: 2, y: 2};  right: []
solve([asin(x + y) - 4, x - y], [x, y])   # SymPy: {x: sin(4)/2, y: sin(4)/2};  right: []
```

At `x = y = 2` the first equation is `4 = 0`, and `asin` has no value 4. sympy-Bela
puts the solution into every equation that had to be inverted.

A condition made of several relations was taken for an equation.
`reduce_inequalities((r < 1) | (r > 2), r)` is `False` in SymPy, and
`solve([x**2 - 4, (x > 1) | (x < -3)], x)` raises `AttributeError`. Bela gives the
condition, and `Eq(x, 2)`.

Regression: `tests/py/solvers/solvers/test_solve_checks_solutions.py`.
