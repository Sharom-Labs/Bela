# Elimination divides by zeros written in another form

SymPy 1.14.0 takes a number or function whose zero test is undecided for
nonzero, and divides by it. With

```python
from sympy import *
q = log(6) - log(2) - log(3)            # zero
x, a, b = symbols("x a b")
g = sin(x)**2 + cos(x)**2 - 1           # zero
N = Matrix([[q, 1, 2, 3], [q, 2, 4, 7], [0, 1, 1, 5], [0, 2, 5, 9]])
```

| Call | SymPy 1.14.0 | Correct |
| --- | --- | --- |
| `N.LUsolve(Matrix([1, 2, 3, 4]))` | a vector with an element near 5.7e+132 | the first column is zero: no inverse |
| `N.inv()` | a matrix with elements near 1e+133 | no inverse |
| `Matrix([[1, 2], [2, 4]]).cramer_solve(Matrix([1, 3]))` | `[zoo, zoo]` | no unique solution |
| `linsolve([g*a + b - 1, b - 2], a, b)` | `{(-1/g, 2)}` | the equations say `b = 1` and `b = 2` |
| `solve(q*x**2 + x + 1, x)` | `[nan, zoo]` | `[-1]` |
| `gcd(q*x + x**2 - x, x - 1)` | `1` | `x - 1` |

The same happens with an `iszerofunc` that leaves the question open:
`LUsolve` of `[[0, 2], [3, 4]]` then divides by the zero in the corner, and
returns `nan`.

Some numbers that are zero have no proof at hand, such as
`z = atan(1) + atan(2) + atan(3) - pi`. SymPy gives
`Matrix([[z, z], [1, 2]])` the rank 2 and an inverse with `1/z` in it. Also,
`(sqrt(2)*z).equals(0)` is `False` in SymPy, because it solves
`s*z = 0` for `s` and finds that `sqrt(2)` isn't 0. sympy-Bela raises an error for
the rank and the inverse, and `equals` returns `None`. The determinant needs
no division, and has a value either way.

Bela has one test for whether an expression is zero for all values of its
symbols. Elimination, triangular and diagonal systems, linear and
polynomial solvers, and polynomial gcds use it before they divide. They take
another pivot, raise `NonInvertibleMatrixError`, or drop the vanishing
leading term. If the test can't tell, they raise a `ValueError` or stay
unevaluated instead of dividing. A given `iszerofunc` still decides where it
has an answer.

Tests: `tests/py/solvers/test_hidden_zeros.py`.
