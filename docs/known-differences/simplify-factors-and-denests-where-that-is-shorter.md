# `simplify` factors, rationalizes, and denests where that is shorter

sympy-Bela's `simplify` takes further steps after those that SymPy 1.14.0 has:
factoring, also inside of functions, rationalizing and denesting numbers, and
recognizing zero. A step is taken only if the result is shorter by the measure in
use. The value is the same, but the form can differ:

```python
from sympy import *
x, y = symbols('x y')
a, b = symbols('a b', positive=True)
simplify(x**2 + 2*x + 1)            # SymPy: x**2 + 2*x + 1;  Bela: (x + 1)**2
simplify(sqrt(5 + 2*sqrt(6)))       # SymPy: unchanged;       Bela: sqrt(2) + sqrt(3)
simplify(sqrt(a**2 + 2*a*b + b**2)) # SymPy: unchanged;       Bela: a + b
```

This is a difference of form, not a mistake in SymPy. Nine tests and five
docstring examples of SymPy compare the result of `simplify` with a longer
form. For each of them, both forms agree at 40 random points to 25 digits, and
their difference simplifies to zero:

| Test | SymPy's operations | Bela's |
| --- | --- | --- |
| `test_laplace.py::test_laplace_transform` | 11 | 8 |
| `test_meijerint.py::test_recursive` | 23 | 19 |
| `test_simplify.py::test_issue_6811` | 9 | 5 |
| `test_continuous_rv.py::test_beta` | 20 | 7 |
| `test_continuous_rv.py::test_random_parameters` | 14 | 11 |
| `test_compound_rv.py::test_normal_CompoundDist` | 14 | 11 |
| `test_compound_rv.py::test_Compound_Distribution` | 11 | 9 |
| `test_piecewise.py::test_piecewise_integrate1ca`, `1cb` | 12 | 10 |

Functions that simplify inside, such as `solve` and `integrate`, use SymPy's
steps only.

Regression: `tests/py/simplify/simplify/test_wider_simplify.py`.
