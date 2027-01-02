# Solvers of polynomial systems lose the solutions without radicals

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import solve, symbols
from sympy.solvers.polysys import solve_poly_system
x, y = symbols("x y")
solve([x**2 + y**2 - 4, y - x**3 + 1], [x, y])         # []
solve([x**5 - x - 1], [x])                             # []
solve_poly_system([x**3 + y**2 - 2, x**2 + y**3 - 2], x, y)
# [(1, 1), (-1 - I, -1 - I), (-1 + I, -1 + I)]
```

The circle and the cubic curve of the first system meet in six points, of
which two are real: close to (1.352, 1.473) and (-0.919, -1.776). The
third system has nine solutions, not three. `[]` is also the answer for a
system that has no solution, so nothing tells the two apart.

`solve_generic` goes through the roots of one polynomial in the last unknown,
and `roots` lists only those it can write with radicals. The docstring of
`solve_poly_system` describes this for `strict=False`; SymPy's own tests pin
`[]` for `x**5 - x + 1` and note that the solutions should ideally use
`CRootOf`.

sympy-Bela lists every solution of a system with finitely many: with radicals where
it can, and otherwise with each value a polynomial in one `CRootOf`. When a
parameter in the coefficients rules that out, `solve_poly_system` and `solve`
raise `NotImplementedError`, and `nonlinsolve` returns the condition.
`solve_poly_system(..., strict=True)` still raises `UnsolvableFactorError` for
solutions without radicals. `[]` and `None` mean that there is no solution.

Regression: `tests/py/solvers/polysys/test_solutions_without_radicals.py`.
