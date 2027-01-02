# `integrate` changes the principal logarithm in `sqrt(x)*log(x)`

Abbasi's Stewart #37 and #57 return the same antiderivative after renaming the integration variable. SymPy 1.14 selects a branch containing `-log(1/x)` in place of `log(x)` when `Abs(x) > 1`. On the negative real axis these principal values differ by `2*pi*I`. The derivative there is `-sqrt(x)*log(1/x)` rather than `sqrt(x)*log(x)`; `x = -25/11` and `x = -2` are both in the returned branch.

```python
from sympy_bela.sympy import Symbol, integrate, log, sqrt

x = Symbol("x")
integrate(sqrt(x)*log(x), x)
integrate(x*log(x)/sqrt(x**2 - 1), x)
```

The second expression is the related Stewart #323 case, where secant
substitution originally left only a partial real chart.

sympy-Bela keeps the original principal values and integrates by parts on the first expression. Its primitive is `2*x*sqrt(x)*(log(x) - 2/3)/3`; direct differentiation gives `sqrt(x)*log(x)` without the reciprocal-log identity. On the cut itself the derivative check compares the principal boundary values, not a derivative across the cut.
