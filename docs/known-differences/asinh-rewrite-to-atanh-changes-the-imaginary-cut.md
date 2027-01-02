# Rewriting `asinh` to `atanh` changes its principal value on the imaginary cut

SymPy 1.14 rewrites `asinh(x)` as `atanh(x/sqrt(1 + x**2))`. Substituting
`x = 2*I` gives `log(2 + sqrt(3)) - I*pi/2`, but the principal inverse
hyperbolic sine is `log(2 + sqrt(3)) + I*pi/2`. The same discrepancy
occurs with reversed signs at `-2*I`, and the rewritten expression divides
by zero at `x = ±I` although `asinh(±I) = ±I*pi/2`.

```python
from sympy import I, Symbol, asinh, atanh

x = Symbol('x')
print(asinh(x).rewrite(atanh).subs(x, 2*I).evalf())
print(asinh(2*I).evalf())
```

sympy-Bela keeps the short formula for known-real arguments. For unrestricted
arguments it uses `2*atanh(x/(1 + sqrt(1 + x**2)))`. If `A` is the principal
`asinh(x)`, then `cosh(A) = sqrt(1 + x**2)` on that branch and the argument
of `atanh` is `tanh(A/2)`. Since `|Im(A)| <= pi/2`, `A/2` stays in the
principal inverse strip, including on the imaginary cut.
