# Definite integrals are undefined at single parameter values

Verified on SymPy 1.14.0:

```python
from sympy import *
x = symbols('x')
a, b = symbols('a b', real=True)
integrate(sqrt(a + x**2), (x, 0, 1)).subs(a, 0)                        # nan
integrate(exp(-a**2*x**2 + b*x), (x, -oo, oo)).subs(b, 0)              # TypeError
integrate(exp(-a**2*x**2), (x, 0, oo)).subs(a, 0)                      # TypeError
```

- The integral of `sqrt(x**2)` over `(0, 1)` is `1/2`. sympy-Bela computes the
  integral at a parameter value where the general form is undefined, and adds
  it as a case with `Eq(a, 0)` when it is finite and no denominator can vanish
  between the limits at that value.
- A factor `b/b` in the general form is canceled if the form is undefined
  only for that reason.
- The conditions of the last two contain `arg(b)` and `arg(a)`, and `arg(0)` is
  undefined. Zero is in no sector, so Bela takes such a comparison in a
  `Piecewise` as false. The integral itself remains, which `doit()` evaluates.

Regression: `tests/py/integrals/test_exceptional_parameters.py`.
