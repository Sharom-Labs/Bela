# `evalf` gives numbers for divergent integrals

On SymPy 1.14.0:

```python
from sympy import Integral, N, Rational, Symbol, integrate, log, oo, sqrt, tan

y = Symbol('y')
print(N(Integral(1/(y + 1), (y, 1, -3))))
# -0.e+219
print(N(Integral(1/(y - Rational(1, 3)), (y, 0, 1))))
# 0.e+1
print(N(Integral(tan(y), (y, 0, 2))))
# -0.e+0
print(N(Integral(1/sqrt(y), (y, 1, oo))))
# 0.e+52
p, r = Symbol('p'), Symbol('r')
print(integrate(log(r + y), (y, 0, p)).subs({p: 2, r: -2}))
# nan
```

The first four integrals diverge: the integrands grow like `1/t` at a
distance `t` from `-1`, `1/3`, and `pi/2`, and the primitive `2*sqrt(y)` of
the fourth is unbounded. The numbers are what a quadrature returns when its
passes don't settle, and none of their digits means anything. sympy-Bela looks for
the singular points between the limits, returns the integral unchanged if it
diverges at one of them or at infinity, and otherwise integrates from each
point outwards. If it can't find all of them, two passes of the quadrature
have to agree.

The last integral is finite: with `u = y - 2` it is the integral of `log(u)`
over `(-2, 0)`, `2*log(2) - 2 + 2*I*pi`. The general form contains
`p*log(p + r) + r*log(p + r)`, which is `0*log(0)` at `p = -r`. Bela gives the
limit there as a case of its own.

`tests/py/core/evalf/test_evalf_integral_divergent.py` and
`tests/py/integrals/test_exceptional_parameters.py` compare with closed forms.
