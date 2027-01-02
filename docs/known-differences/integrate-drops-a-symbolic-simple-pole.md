# `integrate` drops a symbolic simple pole

Pinned SymPy 1.14.0 returns `-2401*x` for:

```python
from sympy import Symbol, cot, integrate, pi

x = Symbol('x')
p = Symbol('p', positive=True)
f = cot(p)/(x - 2) - 2401
F = integrate(f, x)
print(F)
print((F.diff(x) - f).subs({p: pi/4, x: 3}))  # -1, not zero
```

On the real interval `x > 2`, `log(x - 2)` is an ordinary primitive of
`1/(x - 2)`. The missing term is `cot(p)*log(x - 2)`. For `p = pi/4`
and `x = 3` the integrand is `1 - 2401` and the returned expression has
slope `-2401`. Both points are interior to the defined domain, so neither
branch conventions nor a constant of integration explains the error.

The seed-877 replay of historical record 284 retained the logarithmic
term on both sympy-Bela interfaces. Its literal mutation replaces 2401 by 6561
and has the same exact residual. Independent Arb checks first separated
both reference residuals; the substitutions above give rational witnesses.
