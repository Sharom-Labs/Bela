# Nested absolute values lose real solutions

SymPy 1.14.0 inverts `Abs(u) = c` for a set of values `c`, and gives up all of them if
one is negative:

```python
from sympy import *
x = symbols('x')
solveset(Abs(Abs(x) - 1) - 5, x, S.Reals)   # SymPy: EmptySet;  right: {-6, 6}
solveset(Abs(Abs(x) - 3) < 4, x, S.Reals)   # SymPy: Reals;     right: Interval.open(-7, 7)
```

`Abs(x)` can't be -4, but it can be 6. sympy-Bela drops only the negative values. Where the
sign isn't known, each value has its own condition. For real `a` and `b`,
`Abs(Abs(x + 3) - a) - b` has solutions with `Abs(x + 3) = a + b` and with
`Abs(x + 3) = a - b`. SymPy asks for `a - b >= 0` for all four, and loses `x = 1` and
`x = -7` at `a = 1, b = 3`.

Regression: `tests/py/solvers/solveset/test_nested_absolute_values.py`.
