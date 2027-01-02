# Laplace transform of a shifted delta orders an unassumed location

Verified on SymPy 1.14.0:

```python
from sympy import DiracDelta, laplace_transform, symbols
t, a, s = symbols('t a s')
laplace_transform(DiracDelta(t-a), t, s)  # TypeError
laplace_transform(DiracDelta(t-2*a), t, s)
```

The unilateral integral includes the support point when `a >= 0` is
real (including the endpoint under the transform's `0^-` convention),
and yields zero when `a < 0`. Ordering `re(a)` as a Boolean does not
establish support on the real integration ray. sympy-Bela retains a
piecewise transform for real `a`, or the original transform when the
location is not known to be real.

Regression: `tests/py/integrals/laplace/test_laplace.py::test_shifted_delta_transform_keeps_the_support_condition`.
