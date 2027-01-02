# Solve returns no solution for an equation that holds on a region

# Solve returns no solution for an equation that holds on a region

Verified on SymPy 1.14.0:

```python
from sympy import S, solve, sqrt, symbols
x = symbols('x')
z = sqrt(2*x + 1)/sqrt(x) - sqrt(2 + 1/x)
solve(z)        # []
z.subs(x, 1)    # 0
```

The two terms are equal for every positive `x` and differ by a sign on a part
of the rest, so the equation has infinitely many solutions, and `[]` says that
there are none. In the same way SymPy returns `[]` for
`solve(sqrt(x**2) - x, x)`, which holds on the right half plane. A list of solutions can't represent a region:
sympy-Bela raises `NotImplementedError` and points to `solveset`, which returns the
condition set. For a positive `x`, where the equation is an identity, both
return `[]`, as `solve` does for every identity.

Regression: `tests/py/solvers/test_solution_sets.py::test_solve_does_not_hide_a_region_of_solutions`.
