# Laplace transforms with parameters give zero, two-sided functions, or impossible conditions

Verified on SymPy 1.14.0:

```python
from sympy import *
t, s, a, b = symbols('t s a b'); r = symbols('r', real=True)
c = symbols('c', positive=True); n = symbols('n', integer=True, positive=True)
inverse_laplace_transform(1/(s*s**b), s, r)            # 0
inverse_laplace_transform(1/(sqrt(s)*s**b), s, r)      # 0
inverse_laplace_transform(s**n, s, r)                  # r**(-n - 1)*Heaviside(r)/gamma(-n)
inverse_laplace_transform(gamma(s), s, r)              # exp(-exp(-r))
inverse_laplace_transform(2**s/s, s, r)                # Heaviside(r + log(2))
inverse_laplace_transform(1/(s**b*(s + 1)), s, r)      # TypeError
inverse_laplace_transform(s/(a + s)**b, s, r, noconds=False)[1]  # True
laplace_transform(Piecewise((1, t < a), (0, True)), t, s)
# (exp(-a*s)/s, 0, (a > 0) & (a < 0) & Ne(1/a, 0))
laplace_transform(Piecewise((1, (t > 1) & (t < c)), (0, True)), t, s)[0]
# -exp(-c*s)/s + exp(-s)/s
```

- Only the zero function has the inverse 0. `1/(s*s**b)` is
  `1/s**(b + 1)`, with the inverse `r**b*Heaviside(r)/gamma(b + 1)`; at
  `b = 1` that is `r`, the inverse of `1/s**2`. sympy-Bela merges the powers of one
  base first.
- `1/gamma(-n)` is 0 for the positive integers `n`, where the inverse of
  `s**n` is a derivative of `DiracDelta(r)`. Bela leaves it unevaluated.
- A Laplace transform integrates over `t >= 0`, so that its inverse is 0 for
  `r < 0`. `exp(-exp(-r))` isn't: `gamma(s)` is its integral over the whole
  line. No function on `t >= 0` has the transform `gamma(s)`, which grows faster
  than every exponential, nor `2**s/s`, whose inverse would start at
  `r = -log(2)`. Bela leaves both unevaluated.
- The inverse of `s*F(s)` is the derivative of the inverse of `F` only if that
  one starts at 0. For `F = (a + s)**(-b)` it does for `re(b) > 1`, which Bela
  gives as the condition; at `b = 1` the inverse has a `DiracDelta(r)`.
- The function that is 1 for `0 < t < a` has the transform
  `(1 - exp(-a*s))/s` if `a > 0`. SymPy's result has another value, under a
  condition that never holds.
- The last function is 0 for `c <= 1`, where SymPy's transform is negative.
  Bela's result has a factor `Heaviside(c - 1)`.

Regression: `tests/py/integrals/laplace/test_laplace_symbolic_parameters.py`.
