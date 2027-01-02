# Rayleigh and reciprocal CDFs escape their support

SymPy 1.14 evaluates the Rayleigh CDF formula below zero, where it gives a
positive probability. Its reciprocal CDF also continues integrating beyond
the right endpoint, giving probabilities greater than one.

```python
from sympy.stats import Rayleigh, Reciprocal, cdf

cdf(Rayleigh('R', 2))(-1)            # 1 - exp(-1/8), should be 0
cdf(Reciprocal('L', 2, 8))(16)      # log(8)/log(4), should be 1
```

A Rayleigh variable is nonnegative. Integrating its density from zero to
`x > 0` gives `1 - exp(-x**2/(2*sigma**2))`; on `x <= 0` the CDF is zero.
The reciprocal variable is supported on `[a, b]`. Its CDF is zero up to `a`,
`(log(x) - log(a))/(log(b) - log(a))` for `a < x < b`, and one from `b`
onward. sympy-Bela restricts both formulas to their domains and saturates the
integrated reciprocal CDF too. This correction concerns cumulative
probabilities, not the separate `density` operation.
