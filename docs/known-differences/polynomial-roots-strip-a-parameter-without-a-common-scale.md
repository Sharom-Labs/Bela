# Polynomial roots strip a parameter that is not a common scale

A parameter can be taken out of a polynomial's roots by `x = a**k*y` only
if every term then has the same power of `a`. Pinned SymPy 1.14.0 compares
the powers of the parameter in reverse order without that check. It
rewrites the roots of `x**3 + a*x + a**3` as `a` times those of
`x**3 + x + 1`. But `x = a*y` gives `a**3*y**3 + a**2*y + a**3`, whose
middle term has another power.

At `a = 2` the real root of `x**3 + 2*x + 8` is about `-1.670245`, while
twice the real root of `y**3 + y + 1` is about `-1.364656`. The sums over
pairs of roots are 2 and 4 by Vieta's formulas.

sympy-Bela strips a parameter only where one scale fits every term.

```python
from sympy import RootSum, symbols, tan

a, x = symbols("a x")
RootSum(x**3 + a*x + a**3, tan, x)
```
