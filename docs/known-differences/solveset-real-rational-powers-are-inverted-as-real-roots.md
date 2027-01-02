# Real-domain `solveset` reads `x**(p/q)` as a real root

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Rational, S, Symbol, solveset
x = Symbol('x')
print(solveset(x**Rational(1, 5) + 1, x, S.Reals))   # {-1}, not EmptySet
print(solveset(x**Rational(2, 5) - 1, x, S.Reals))   # {-1, 1}, not {1}
print(solveset(x**Rational(4, 3) - 16, x, S.Reals))  # {-8, 8}, not {8}
```

`x**(p/q)` is the principal power `exp((p/q)*log(x))`; restricting the
domain of `x` to the reals does not turn it into `real_root`. For `x < 0`
the principal power has argument `p*pi/q`, which is not a multiple of `pi`
when `q > 1` does not divide `p`, so it is not real and cannot equal a
real target. At `x = -1`, `(-1)**(1/5) = cos(pi/5) + I*sin(pi/5)`, and the
residual at `x = -8` of the last equation is `16*(-1)**(1/3) - 16`, about
`-8 + 13.9*I`. For `x >= 0` the power is nonnegative, so the real solutions
are those of the nonnegative branch only. SymPy's own complex domain and
`solve` agree; only the real-domain inversion differs. SymPy's suite
already expects `x**Rational(3, 5) + 1` to have no real solution.

sympy-Bela restricts the targets of an odd-denominator rational power to
`[0, oo)` (`(0, oo)` for a negative exponent) before inverting.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_real_rational_power_is_the_principal_power`.

## Inequalities and domains

`continuous_domain(x**Rational(1, 3), x, S.Reals)` gives `Reals`, and the
inequality solver builds on it: `solveset(x**Rational(1, 3) < 1, x, S.Reals)`
gives `(-oo, 1)`. At `x = -1` the power is `1/2 + sqrt(3)*I/2`, which is not
below 1. Bela gives `[0, oo)` and `[0, 1)`. `real_root(x, 3)` is the real
root and keeps the whole line.

For `tan(r)**Rational(1, 3) <= tan(r)` SymPy looks for roots where `tan(r)` is
negative and raises `TypeError`, also when the condition is only a part of a
`Piecewise`. Bela leaves these points out; `as_set` raises
`NotImplementedError` and the `Piecewise` keeps its condition.

Regression: `tests/py/calculus/test_rational_power_domains.py`.
