# Laplace tables contain wrong rows and lose branch conditions

Verified on SymPy 1.14.0:

```python
from sympy import *
t = symbols('t', positive=True); s = symbols('s')
laplace_transform(log(2*t + 3), t, s)[0]
# 2*(log(3) - 2*exp(s/6)*Ei(-s/3)/s)/s
laplace_transform((2*t + 3)**Rational(-3, 2), t, s)[0]
# first term 2*sqrt(3)/3
laplace_transform(t*exp(-2*t**2), t, s)[0]
# -sqrt(2)*s*erfc(sqrt(2)*s/4)/(16*sqrt(pi)) + 1/4
laplace_transform(besselj(0, sqrt(t**2 + 3*t)), t, s)[0]
# exp(3*s - 3*sqrt(s**2 + 1))/sqrt(s**2 + 1)
laplace_transform(1/(t + 1), t, s)[0]
# -exp(-s)*Ei(-s)
inverse_laplace_transform(1/(sqrt(s) + 1)**2, s, t)
# -2*sqrt(t)/sqrt(pi) + (1 - 2*t)*(erf(sqrt(t)) - 1)*exp(t) + 1
inverse_laplace_transform(1/(s*(s - 1)*sqrt(s + 2)), s, t)
# -2*sqrt(t)/sqrt(pi) + exp(t)*erf(sqrt(t))
```

None of these agrees with the defining integral. With `c = b/a`, the
corrected forward rows are:

- `1/(a*t + b)`: `exp(c*s)*expint(1, c*s)/a`;
- `(a*t + b)**(-3/2)`: `2*(1 - sqrt(pi*c*s)*exp(c*s)*erfc(sqrt(c*s)))/(a*sqrt(b))`;
- `t*exp(-a*t**2)`:
  `1/(2*a) - sqrt(pi)*s*exp(s**2/(4*a))*erfc(s/(2*sqrt(a)))/(4*a**(3/2))`;
- `log(a*t + b)`: `(log(b) + exp(c*s)*expint(1, c*s))/s`;
- `besselj(0, a*sqrt(t**2 + b*t))`:
  `exp(b*(s - sqrt(s**2 + a**2))/2)/sqrt(s**2 + a**2)`.

The form `-Ei(-z)` equals `expint(1, z)` only for positive `z`; elsewhere
in the half-plane it is off by `I*pi`, so sympy-Bela returns `expint`.

The inverse rows with a wrong value are `(sqrt(s) + b)**-2`,
`(sqrt(s) + b)**-4`, `sqrt(s)/((s - b)*(sqrt(s) + a))` (an `erfc` for an
`erf`), `sqrt(s)/(a*sqrt(s) + b)**3` and `1/(sqrt(s)*(a*sqrt(s) + b)**3)`
(the scale `a` is lost), and `1/(s*(s - a)*sqrt(s + b))`, whose row holds
only for `b = 0`.

SymPy also applies a row where it doesn't hold, such as
`bessely(0, a*t)` for a negative `a`, and `1/sqrt(3 - 4*s**2)`, where the
square root of a negative leading coefficient is pulled out. Bela applies
a row only on parameters for which it holds in the whole half-plane of
convergence, and otherwise leaves the transform unevaluated.

Regression: `tests/py/integrals/laplace/test_laplace_table_values.py` and
`tests/py/integrals/laplace/test_inverse_laplace_table_values.py` compare
every row with quadrature.
