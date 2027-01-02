# Solveset leaves a refuted radical root undecided

# Solveset leaves a refuted radical root undecided

Verified on SymPy 1.14.0:

```python
from sympy import S, solveset, sqrt, symbols
R = symbols('R')
eq = sqrt(2)*R*sqrt(1/(R + 1)) + (R + 1)*(sqrt(2)*sqrt(1/(R + 1)) - 1)
solveset(eq, R, S.Complexes)
```

The cubic `R**3 - 5*R**2 - 5*R - 1` has the roots 5.879, -0.287, and -0.592.
SymPy returns the first two, and leaves the third one in a `ConditionSet`
because `checksol` can't decide it. At this root the equation has the value
-0.816, so it is no solution, and sympy-Bela leaves it out: the set has the first two
roots and no condition.

Regression: `tests/py/solvers/test_solution_sets.py::test_radical_roots_are_decided`.
