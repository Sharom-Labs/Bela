# `solve` leaves out equations that it can't solve

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import exp, sin, solve, symbols
a, b, x, y, z = symbols("a b x y z")
solve([a*x - 1, (x**2)**y + x - 5], x)            # [(1/a,)]
solve([x - a, sin(x) - b], x)                     # [(a,)]
solve([x - 1, a - b], x)                          # {x: 1}
solve([x + y - 1, x + y - 2, sin(x) - y], [x, y]) # [(x, sin(x))]
```

`x = 1/a` doesn't solve `(x**2)**y + x - 5 = 0` for general `a` and `y`, and
nothing solves `x + y = 1` together with `x + y = 2`. SymPy solves the
equations that it can, and gives the result without a check against the others.

sympy-Bela puts every solution into every equation. One that fails for general values
of the parameters isn't given, so the answer to all four is `[]`, as it is in
both for `solve([x - a, x - b], x)`. Where Bela can't decide whether an equation
holds, `solve` raises `NotImplementedError`.

An equation without any of the unknowns counts, too. SymPy's own test
`test_issue_5132` expects that
`solve([exp(x)**2 - sin(y) + z**2, 1/exp(y) - 3], x, z)` leaves out the second
equation, and gives solutions with a free `y`. They hold only for
`y = -log(3)`, and Bela gives no solution. To get the condition, solve for `y`
as well.

Regression: `tests/py/solvers/solvers/test_systems_keep_every_equation.py`.
