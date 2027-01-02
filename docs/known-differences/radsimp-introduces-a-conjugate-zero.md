# `radsimp` can introduce an undefined point by multiplying by a zero conjugate

With pinned SymPy 1.14.0:

```python
from sympy import Rational, Symbol, nan, radsimp, sqrt
x = Symbol('x', real=True)
y = Symbol('y', positive=True)
expr = 1/(x + sqrt(y))
point = {x: 2, y: 4}
assert expr.subs(point) == Rational(1, 4)
assert radsimp(expr).subs(point) is nan
```

The rewritten form `(x - sqrt(y))/(x**2 - y)` is equal off the
conjugate zero set. At the witness its denominator is exactly zero,
whereas the input denominator is exactly 4. SymPy's docstring warns of
this specialization hazard; no symbol assumption in this example
excludes it. When sympy-Bela rationalizes a symbolic sum in a denominator and
cannot establish that the new denominator is nonzero, it keeps the original
expression at zeros of the new denominator, or declines the transformation
if the new guard might be complex. This also covers a reciprocal inside
another expression, such as `sin(1/(1 + sqrt(re(x))))` at `x = 1 + I`.
`symbolic=False` is unchanged.

The guarded test also demands an unguarded rationalization of
`1/(sqrt(2)*a + sqrt(3) + sqrt(5) + sqrt(7))`. At
`a = (sqrt(3) + sqrt(5) - sqrt(7))/sqrt(2)` the conjugate with signs
`-sqrt(3) - sqrt(5) + sqrt(7)` is zero, but the original denominator is
`2*(sqrt(3) + sqrt(5))`. The rationalized denominator contains that
conjugate factor, so the demanded quotient is undefined at a valid input.

The grouped radicals in the `radsimp` doctest have the same problem.
For `a = 1`, `b = y = 0`, and `x = sqrt(5)/sqrt(2)`, the denominator
`(a + b)*sqrt(5) + (x + y)*sqrt(2)` is `2*sqrt(5)`, but the proposed
rationalized denominator `5*(a+b)**2 - 2*(x+y)**2` is zero.

The same identity applies to a central scalar multiplying a noncommutative
factor `A`. The input `A/(x + sqrt(2))` is still defined at `x = sqrt(2)`,
but the unguarded result `(x*A - sqrt(2)*A)/(x**2 - 2)` is not.
