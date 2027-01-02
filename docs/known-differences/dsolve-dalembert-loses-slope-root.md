# `dsolve` loses the principal slope root in a d’Alembert equation

For `x*y' + y - 4*sqrt(y') = 0` (Abbasi row 4394), pinned SymPy 1.14.0
and the measured sympy-Bela dialect give identical printed answers and
`srepr`. Put `z = sqrt(4 - x*y)`. The first reported curve is
`z/2 - log(x) + log(z - 2) = C1`. At `x=1, y=-5` the logarithms are
regular (`z=3`), and the partial derivative with respect to `y` is
`-1/4`, so the implicit slope is well-defined. Select `C1=3/2` so the
curve passes through that point. Implicit differentiation gives `y'=1`,
and the original ODE residual is **−8**. The other branch cannot validate
the bad sibling.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x, u = s.symbols("x u")
y = s.Function("y")(x)
d = y.diff(x)
ode = x*d + y - 4*s.sqrt(d)
z = s.sqrt(4 - x*y)
curve = z/2 - s.log(x) + s.log(z - 2)
assert s.Eq(curve, s.Symbol("C1")) in s.dsolve(ode, y)
phi = curve.xreplace({y: u})
point = {x: 1, u: -5}
assert phi.subs(point) == s.Rational(3, 2)
assert phi.diff(u).subs(point) == -s.Rational(1, 4)
slope = (-phi.diff(x)/phi.diff(u)).subs(point)
assert slope == 1
assert ode.xreplace({y: -5, d: slope}).subs(x, 1) == -8
```
