# Periodic inequalities are solved on one period only

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Interval, S, Symbol, cos, sin, solveset
x = Symbol('x')
print(solveset(sin(x) > 0, x, S.Reals))            # Interval.open(0, pi)
print(solveset(sin(x) < 0, x, Interval(-1, 1)))    # EmptySet, not [-1, 0)
print(solveset(cos(x) > 0, x, Interval(-2, 2)))    # Interval.Ropen(0, pi/2)
```

For an unbounded domain, `solve_univariate_inequality` replaces the domain
with `[0, period)` and returns the result as the whole solution set. Over
the reals `sin(x) > 0` holds on every `(2*k*pi, (2*k + 1)*pi)`, so
`(0, pi)` omits infinitely many solutions (for example `x = 7`). A bounded
domain is solved over the reals first and then intersected, so the cut
also loses solutions inside small intervals: `sin(-1/2) < 0`, yet the
answer on `[-1, 1]` is empty; `cos(-1) > 0`, yet `(-pi/2, 0)` is missing on
`[-2, 2]`. The same holds for `reduce_inequalities` and `solve`
(`solve(sin(x) > 1/2)` gives `pi/6 < x < 5*pi/6`), and for `simplify`:
`simplify(And(sin(x) > 0, x < 3))` gives `(x > 0) & (x < 3)`, which is false
at `x = -5`, where `sin(-5) > 0`. sympy-Bela leaves that condition as it is.

Bela solves a periodic inequality on a bounded interval directly on that
interval. Over the reals it returns the union of all translates of the
one-period solution `S`, as
`ImageSet(Lambda((t, n), t + n*period), ProductSet(S, Integers))`; the
relational form is `Contains(x, that set)`.

Adopted pinned assertions (`just/reference/sympy_adoptions.py`), each with
the original input:
- `solvers/tests/test_inequalities.py::test_trig_inequalities`: the six
  one-period `isolve(..., relational=False)` results are now the first
  factor of the result's `ProductSet`, with `Integers` as the second.
- `solvers/tests/test_solvers.py::test_solve_inequalities`:
  `solve(sin(x) > S.Half)` is membership in the translates of
  `pi/6 < x < 5*pi/6`.
- `functions/elementary/tests/test_piecewise.py::test__intervals`: the pieces
  of `Piecewise((-cos(x), sin(x) >= 0), (cos(x), True))` over the reals are
  infinitely many, so `_intervals` reports that it cannot list them instead
  of giving `(0, pi)` alone. A definite integral over a finite interval
  solves the condition on that interval.

Regression: `tests/py/solvers/inequalities/test_periodic_inequalities.py`.
