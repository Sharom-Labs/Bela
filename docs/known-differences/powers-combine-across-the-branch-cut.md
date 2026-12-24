# Powers combine across the branch cut

Verified on SymPy 1.14.0:

```python
from sympy import I, N, Rational, Symbol, exp, log, powdenest, powsimp, symbols

a, b, y = symbols("a b y")
e = exp(y * (log(a) + log(b)))
values = {a: -1, b: -1, y: Rational(1, 2)}
assert powdenest(e) == (a * b) ** y
assert abs(N(e.subs(values)) + 1) < 1e-10  # -1
assert powdenest(e).subs(values) == 1

p = Symbol("p", positive=True)
third = Rational(1, 3)
e = (-1 - I * p) ** third / (1 + I * p) ** third
assert powsimp(e) == (-1) ** third
assert abs(N(e.subs(p, 2)) - N((-1) ** (-third))) < 1e-10
```

The sum of two principal logarithms is the logarithm of the product only up to
a multiple of `2*pi*I`, so the exponential stays unless `y` is an integer or
the logarithms are real. For powers of `-b` and `b`, `(-b)**s = (-1)**s * b**s`
holds when `b` is positive or below the real axis; above it the power of `b`
is the one that moves. The powers stay apart when the side isn't known.

Regression: `tests/py/calculus/test_branch_cuts_and_poles.py::test_powdenest_keeps_the_principal_logarithm`.
