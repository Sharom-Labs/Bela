# Beta density and CDF escape the support

Pinned SymPy 1.14.0 extends the beta kernel past the declared support
`[0, 1]`, and the CDF integrates that extension rather than saturating.
An affine density transform inherits the same extraneous mass.

```python
import sympy as s
from sympy.stats import Beta, P, cdf, density

assert s.__version__ == '1.14.0'
X = Beta('X', 2, 3)
t = s.Rational(9, 8)
assert density(X)(t) == s.Rational(27, 128)
assert density(2*X - 1)(2*t - 1) == s.Rational(27, 256)
assert cdf(X)(t) == s.Rational(4131, 4096)
assert P(X <= t) == 1
x = s.Symbol('x', real=True)
assert s.integrate(12*x*(1-x)**2, (x, 0, 1)) == 1
```

The normalized density is `12*x*(1-x)**2` on `[0,1]` and zero off it.
The CDF is 0 below the support and 1 above it. bela guards the density
and integrates the kernel only on the CDF's interior branch.


## Exponential tails must also respect the lower endpoint

For an exponential law of rate `r > 0`, the density vanishes below
zero. The strict survival probability is `1` for thresholds `z ≤ 0`
and `exp(-r*z)` for `z > 0`; the probability below `z` is its
complement because the distribution has no atoms. Using `exp(-r*z)`
for an undeclared threshold would give a probability greater than
one at `z = -1`, while using `0` for the probability below every `z`
would fail at `z = 1`. Bela retains the support dependence.
