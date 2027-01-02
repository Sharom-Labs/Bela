# Inequalities drop the critical points they can't decide

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Abs, S, solveset, symbols
x = symbols("x")
solveset(x**3 - 3*x + 1 > Abs(x), x, S.Reals)
# Interval.open(-sqrt(5)/2 - 1/2, oo)
```

At `x = 1` the left side is -1 and the right side 1. The solution is close to
`(-1.618, 0.254)` and `(1.861, oo)`.

The two missing ends are roots of `x**3 - 4*x + 1`. Its three roots are real,
but Cardano's formula writes them with imaginary parts that cancel, and
`solveset` leaves their intersection with the domain unevaluated. `solvify`,
which turns the solutions of the equation into a list, takes the finite sets
of a union and leaves out everything else in it.

sympy-Bela isolates the real roots of a polynomial with rational coefficients, and
so knows which of the formulas stand for them: the intersection becomes a
finite set of real expressions, also for the equation alone. `solvify` returns
no list for a union with a part that isn't one, and the inequality then stays
unevaluated.

Regression: `tests/py/solvers/inequalities/test_undecided_critical_points.py`.
