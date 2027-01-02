# `nonlinsolve` drops equations that it can't solve or that have no solution

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import S, asin, log, nonlinsolve, symbols
from sympy.solvers.solveset import substitution
x, y, z = symbols("x y z")
nonlinsolve([asin(x) - 2, y], [x, y])               # {(x, 0)}
substitution([x + y + z, S.One], [x, y, z])         # {(-y - z, y, z)}
nonlinsolve([2**x + 2**y - 3, 4**x + 9**y - 5], x, y)
# {(log(3 - 2**y)/log(2), y)}
substitution([x*(x - log(y)), x*(y - 2)], [x, y])   # {(0, y)}
```

`asin(x) = 2` has no solution (`asin(sin(2))` is `pi - 2`), so the first
system has none; the equation `1 = 0` empties the second. In the third, the
second equation was not solved and was then forgotten: at `y = 1` the tuple
gives `x = 0` and `4**0 + 9 - 5 = 5`. The fourth loses `(log(2), 2)`.

The solver treats "no solution", "could not solve" and "already satisfied" in
the same way when it combines an equation with the solutions found so far.
SymPy's own tests say that the pinned answers of `test_substitution_incorrect`
and the first solution in `test_issue_22413` are wrong.

Other answers with the same cause, or found in the same code:

- `test_issue_17566` and `test_issue_19587` report one point. The complex
  solutions were not found: `3**x*3**y = 1/27` also holds for
  `x + y = -3 + 2*pi*I*k/log(3)`.
- `test_issue_19814` returns `Complexes` as the value of `n`.
- `test_issue_21890` misses the solution `(0, 0)`.
- `test_issue_14565` has a free `n` in its answer.
- The last system of `test_nonlinsolve_complex` uses one integer `n` for two
  independent periods: `y = 2*n*I*pi - log(3)`, and then for every such `y`
  its own `x = log(sin(y)) + 2*k*I*pi`.

sympy-Bela keeps the three outcomes apart. An equation without solution gives
`EmptySet`. An equation it can't solve becomes the condition of a
`ConditionSet`. `test_issue_13961` and `test_substitution_redundant` list
solutions twice, in equal forms; Bela lists them once.

Regression: `tests/py/solvers/solveset/test_nonlinsolve_equation_outcomes.py`.
