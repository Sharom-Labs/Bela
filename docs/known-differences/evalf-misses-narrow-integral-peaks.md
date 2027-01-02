# `evalf` misses narrow peaks in definite integrals

On SymPy 1.14.0:

```python
from sympy import Integral, Rational, Symbol, exp, oo

x = Symbol('x')
print(Integral(1 + exp(-10**7*(x - Rational(1, 3))**2), (x, 0, 1)).evalf())
# 1.00000000000000
print(Integral(exp(-(x - 1000)**2), (x, 0, oo)).evalf())
# 1.83719130389232e-16718
print(Integral(1/(1 + 10**12*(x - Rational(1, 3))**2), (x, 0, 1)).evalf())
# 1.55367e-7
```

The first two integrals are `1.0005604991216397928699...` and
`1.7724538509055160272982...`. The substitutions
`u = sqrt(10**7)*(x - 1/3)` and `u = x - 1000` give the Gaussian integrals
`1 + sqrt(pi/10**7)` and `sqrt(pi)`, respectively, with omitted tails far
below the digits shown. The last integral is
`(atan(2*10**6/3) + atan(10**6/3))/10**6`, about `3.14158815358979e-6`.

Numerical samples can agree even though none are near the peak. sympy-Bela
uses the corresponding definite primitives for these explicit profiles.
`tests/py/core/evalf/test_evalf_integral_narrow_peak.py` records the
independent reference values rather than the sampled ones.
