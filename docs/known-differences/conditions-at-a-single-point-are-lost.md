# Simplified conditions lose single points

SymPy 1.14.0 simplifies conditions of one symbol by intervals, and leaves out a
relation that holds only at single points:

```python
from sympy import *
r = symbols('r', real=True)
simplify(And(r**2 <= 0, r < 1))                     # SymPy: False;  right: Eq(r, 0)
simplify(Piecewise((5, r**2 <= 0), (r + 1, True)))  # SymPy: r + 1, which is 1 at r = 0
```

`(r**2 <= 0) & (r < 1)` is true at `r = 0`. sympy-Bela tries the single points of each
inequality too, and leaves a `Piecewise` as it is where a condition has one.

At a pole, a relation isn't true. `simplify(And(1/x > 1, x < 3))` raises `TypeError`
("Invalid comparison of non-real zoo") in SymPy, and gives `(0 < x) & (x < 1)` in Bela.

Regression: `tests/py/logic/test_conditions_at_single_points.py` and
`tests/py/logic/test_conditions_with_poles.py`.
