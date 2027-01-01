# Rewrites of exponential integrals and Bessel functions hold on part of the plane

Verified on SymPy 1.14.0:

```python
from sympy import Ci, Ei, I, N, Rational, Si, Symbol, besseli, besselj, expint, pi

z = Symbol("z")
above = Rational(-7, 5) + I / 4


def difference(function, target):
    return N((function - function.rewrite(target)).subs(z, above))


assert abs(difference(Ei(z), expint) - 2 * N(pi) * I) < 1e-10
assert abs(difference(Si(z), expint) + N(pi)) < 1e-10
assert abs(difference(Ci(z), expint) - N(pi) * I) < 1e-10
assert abs(difference(besseli(Rational(1, 3), z), besselj)) > 1
```

The forms of `Ei`, `Si`, `Ci`, `Shi`, `Chi`, and `expint` in one another have
the argument `z*exp_polar(I*pi)` or `z*exp_polar(±I*pi/2)`, which is on the
principal sheet for a part of the plane only. Elsewhere they differ from the
function by a multiple of `I*pi` or `pi`. The forms of `besselj` and `besseli`
in each other lack a factor there that depends on the order.

The rewrites here are equal to the function on the whole plane. An argument
that already has a polar factor keeps SymPy's shorter form.

Regression: `tests/py/functions/special/error_functions/test_error_functions.py::test_rewrites_hold_for_every_x`.
