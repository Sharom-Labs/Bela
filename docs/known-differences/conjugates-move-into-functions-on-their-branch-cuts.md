# Conjugates move into functions on their branch cuts

Verified on SymPy 1.14.0:

```python
from sympy import N, Rational, conjugate, li, loggamma, lowergamma, symbols, uppergamma

x, y = symbols("x y")
assert conjugate(loggamma(x)) == loggamma(conjugate(x))
assert conjugate(li(x)) == li(conjugate(x))
assert conjugate(lowergamma(x, y)) == lowergamma(conjugate(x), conjugate(y))
assert conjugate(uppergamma(x, y)) == uppergamma(conjugate(x), conjugate(y))

value = N(loggamma(-Rational(1, 2)))  # 1.2655 - 3.1416*I
assert abs(N(conjugate(loggamma(x)).subs(x, -Rational(1, 2))) - value) < 1e-10
assert abs(N(conjugate(loggamma(x)).subs(x, -Rational(1, 2))) - conjugate(value)) > 6
```

The functions have a branch cut along the negative real axis. There the
argument is its own conjugate, but the value isn't real, so
`f(conjugate(x))` is `f(x)` and not its conjugate. The conjugate moves inside
only when the argument is known not to be negative.

Regression: `tests/py/calculus/test_branch_cuts_and_poles.py::test_conjugate_on_a_branch_cut`.
