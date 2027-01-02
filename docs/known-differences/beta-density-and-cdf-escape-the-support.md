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
The CDF is 0 below the support and 1 above it. sympy-Bela guards the density
and integrates the kernel only on the CDF's interior branch.


## Exponential tails must also respect the lower endpoint

For an exponential law of rate `r > 0`, the density vanishes below
zero. The strict survival probability is `1` for thresholds `z ≤ 0`
and `exp(-r*z)` for `z > 0`; the probability below `z` is its
complement because the distribution has no atoms. Using `exp(-r*z)`
for an undeclared threshold would give a probability greater than
one at `z = -1`, while using `0` for the probability below every `z`
would fail at `z = 1`. Bela retains the support dependence.


## Conditioning on a real observation

For independent real normal variables `X` and `Y`, the conditional law of
`X + Y` given `Y = y` is the law of `X` translated by `y`. Its density at
`z` is `f_X(z - y)` for real `y`, with the same variance as `X`. The
upstream `given` example prints this branch alone. Bela prints the reality
condition explicitly when the observation symbol has no assumptions.
The zero branch is a zero extension outside the observations of the real
law, not a conditional probability law there.


## Distribution functions are 0 below the support and 1 above it

SymPy gives the formula of the support alone for `Gompertz`, `LogLogistic`,
`Maxwell`, `Levy`, `LogCauchy`, `LogitNormal`, and `GaussianInverse`: at -1,
`cdf(LogLogistic('X', 1, 2))` is 1/2 and `cdf(Levy('X', 0, 1))` is complex.
For bounded laws without a guard in the density, such as
`PowerFunction('X', 2, 0, 1)`, it goes on above the upper end, with the value
9 at 3. Bela returns a `Piecewise` that is 0 below the support and 1 above it;
for an argument declared positive, the lower branch disappears.


## The transforms of the quadratic U distribution

For `QuadraticU('Y', 1, 2)` the moment generating function at 1 is
`12*Integral((x - 3/2)**2*exp(x), (x, 1, 2)) = 15*exp(2) - 39*E`, about 4.82.
SymPy's formula gives `-15*exp(2) + 27*E`, a negative number, although the
integrand is positive. Bela integrates the density.


## The noncentral beta distribution at 2

`cdf(BetaNoncentral('x', 1, 1, 1), evaluate=False)(2).doit()` is `2*exp(1/2)` in
SymPy, more than 1. The values lie in `[0, 1]`, so the probability is 1.


## An infinite mean, and a transform with the wrong sign

`E(LogLogistic('x', 1, 1))` is the integral of `x/(x + 1)**2` over the positive
numbers, which is infinite; SymPy gives `nan` for `b <= 1`.

The moment generating function of `Gompertz('X', 2, 3)` at 7/10 is about 1.0993,
also by numerical integration. SymPy's `b*exp(b)*expint(t/a, b)` gives 0.9149:
the order is `-t/a`.
