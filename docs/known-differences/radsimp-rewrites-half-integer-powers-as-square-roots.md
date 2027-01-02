# `radsimp` rewrites `b**(k/2)` as `sqrt(b**k)` off the nonnegative reals

With pinned SymPy 1.14.0:

```python
from sympy import I, Rational, Symbol, radsimp, sqrt
x, y = Symbol('x'), Symbol('y')
expr = 1/(1 + x**Rational(3, 2))
point = {x: -1 + 2*I}
assert radsimp(expr) == (sqrt(x**3) - 1)/(x**3 - 1)
assert abs((radsimp(expr) - expr).subs(point).n()) > 0.5
assert radsimp(sqrt(x)/sqrt(y)**3) == sqrt(x)*sqrt(y**3)/y**3
```

`radsimp` collects a factor `b**e` whose exponent has denominator 2 as
the radicand `b**(2*e)` and rebuilds it as `sqrt(b**(2*e))`. The principal
branches agree only when `|2*e*arg(b)| <= pi`: for `e = 3/2` and
`b = -1 + 2i`, `b**(3/2)` and `sqrt(b**3)` differ in sign, and at `y = -1`
`y**(-3/2)` is `i` while `sqrt(y**3)/y**3` is `-i`. sympy-Bela uses the radicand
only for a rational exponent in `(0, 1/2]` or a provably nonnegative base
with a real exponent; any other such factor is kept as it is, so
`radsimp(sqrt(x)/sqrt(y)**3)` returns its input. The same holds for a
symbolic multiple of a half: with `w = acos(4)**(1/3)`, `radsimp(z**(-w/2))`
is `sqrt(z**w)/z**w` in SymPy, which has the opposite sign at `z = -3`, and
`z**(-w/2)` in Bela.
