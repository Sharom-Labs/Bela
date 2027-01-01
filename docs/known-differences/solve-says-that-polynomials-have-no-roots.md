# solve says that some polynomials have no roots

Verified on SymPy 1.14.0:

```python
from sympy import Rational, Symbol, nroots, solve

a, x = Symbol("a"), Symbol("x")
equation = x**5 + x**3 - 2 ** Rational(1, 3)
assert solve(equation) == []
assert abs(nroots(equation)[0] - 0.88937) < 1e-5
assert solve(a * x**5 - x + 1, x) == []
```

A polynomial of degree five has five roots. For algebraic coefficients the
answer here has the five as `CRootOf` of a polynomial with rational
coefficients. With a symbol in the coefficients, and no solution in radicals,
`solve` raises `NotImplementedError`: an empty list would be a wrong answer.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
