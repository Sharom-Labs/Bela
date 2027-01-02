# Laplace transforms misplace or lose impulses

Verified on SymPy 1.14.0:

```python
from sympy import *
t = symbols('t', positive=True); r = symbols('r', real=True); s = symbols('s')
laplace_transform(DiracDelta(t**2 - 9)*t, t, s)[0]          # s*exp(-3*s)/6
laplace_transform(DiracDelta(t**2 - 3*t + 2)*cos(t), t, s)[0]
# -exp(-s)*cos(s) + exp(-2*s)*cos(s)
inverse_laplace_transform(s/sqrt(s**2 + 1), s, r)           # -Heaviside(r)*besselj(1, r)
inverse_laplace_transform(s*exp(-s)/sqrt(s**2 + 1), s, r)   # ValueError
```

`DiracDelta(y(t))*g(t)` is the sum of `g(x)*DiracDelta(t - x)/Abs(y'(x))`
over the real roots `x` of `y`. SymPy puts the transform variable into `g`
and drops the absolute value, so the first result should be
`exp(-3*s)/2` and the second `exp(-s)*cos(1) + exp(-2*s)*cos(2)`. sympy-Bela
leaves the transform unevaluated when it can't decide whether a root lies
on the ray `t >= 0`.

`s*G(s)` is the transform of the derivative of `Heaviside(t)*g(t)`, which
contains `g(0)*DiracDelta(t)`. The third result needs `DiracDelta(r)`: as
`s` grows, `s/sqrt(s**2 + 1)` tends to 1, not to 0. Bela keeps these terms
for every order, and uses the rule only when the initial values are finite.

Regression: `tests/py/integrals/laplace/test_laplace_table_values.py` and
`tests/py/integrals/laplace/test_inverse_laplace_table_values.py`.
