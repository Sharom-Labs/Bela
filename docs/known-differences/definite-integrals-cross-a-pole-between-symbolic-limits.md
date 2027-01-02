# Definite integrals cross a pole between symbolic limits

Verified on SymPy 1.14.0:

```python
from sympy import *
y, w = symbols('y w')
p = symbols('p', positive=True)
integrate(1/y**2, (y, -w, w))           # -2/w
integrate((y - 1)**(-2), (y, -p, p))    # -1/(p - 1) + 1/(-p - 1)
integrate(sec(y)**2, (y, -p, p))        # 2*sin(p)/cos(p)
```

The first integral diverges for every real `w` except 0, and the others as soon
as the pole is between the limits, for `p >= 1` and `p >= pi/2`. The value is
negative there although the integrands are positive.

sympy-Bela compares each pole (or jump) of the antiderivative with the limits:

- If the limits are real, the value gets the condition under which the pole is
  outside, such as `p < 1`, and the integral stays unevaluated otherwise.
  Nothing is added where assumptions settle it, as for `1/y**2` over
  `(p, 2*p)`.
- If the pole is always between the limits, the integral stays unevaluated
  when their order isn't known.
- For symbols without assumptions the value remains the generic one:
  `integrate(1/y, (y, 1, t))` is `log(t)`. Only limits on both sides of a
  number, such as `(-w, w)`, get a condition, `Abs(w) < 1` for the second
  integral. A pole such as `I*w`, which isn't real for real nonzero `w`, adds
  no condition to a generic value.
- The distribution function of a continuous random variable has no condition
  for a pole at which its density couldn't be integrated: the pole lies
  outside the support.

Regression: `tests/py/integrals/test_symbolic_limits.py`.
