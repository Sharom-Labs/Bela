# `dsolve` drops a forcing branch in the positive Euler chart

In SymPy 1.14.0, the default solve of this equation returns
`Eq(f(x), C1 + x)`:

```python
from sympy import Function, Piecewise, Symbol, dsolve
x = Symbol('x')
f = Function('f')(x)
g = Piecewise((0, x < 0), (1, True))
print(dsolve(f.diff(x) - g, f))
```

At `x = -1` the proposed derivative is 1 but the forcing is 0, so the
exact residual is 1 for every integration constant. The Euler hint for
undetermined coefficients substitutes `x = exp(t)` while matching, which
makes the negative branch disappear. For an unrestricted solving symbol,
sympy-Bela declines that hint on variable-dependent piecewise forcing and uses a
solver that retains both branches. The corrected derivative is 0 at `-1`
and 1 at `1`. See `tests/py/solvers/ode/test_piecewise_euler_forcing.py`.

The three-way adversarial replay also reproduces the same error with a
shifted boundary and scaled forcing. For example, replace `g` above with
`Piecewise((0, x < -3), (6, True))`. SymPy 1.14.0 returns `C1 + 6*x`;
its slope at `x = -7/2` is 6 but the required slope is 0. Both Bela
interfaces return the continuous primitive with branches `0` and
`6*x + 18`, plus an arbitrary constant. Exact polynomial identities on the
two open cells and equality at the boundary certify that primitive.

The branch loss persists when the forcing has a Laurent term. For
`Piecewise((1/x + 5*x, x < -1), (x**3 + x, True))`, the reference
returns `C1 + x**4/4 + x**2/2`. At `x=-2`, its slope is `-10` but
must be `-21/2`. With
`Piecewise((x**2 - 3*x, x < -1), (1/x + x, True))` it returns
`C1 + x**2/2 + log(x)`, whose slope at the same point is `-5/2`
instead of `10`. Neither witness touches the pole at zero.

The seed-883 replay of the second Laurent example also certifies both
Bela results on the open regular intervals. Their left primitive is
`x**3/3 - 3*x**2/2`; the right primitive is
`x**2/2 + log(x) - 7/3 - I*pi`. Both approach `-11/6` at the splice
`x=-1`, and their derivatives match the respective forcing terms away
from the splice and the pole at zero. The check does not tie the
integration constants on opposite sides of that pole.
