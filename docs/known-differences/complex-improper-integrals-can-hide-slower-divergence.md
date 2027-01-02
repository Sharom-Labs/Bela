# Complex improper integrals can hide slower divergence

Pinned SymPy 1.14.0 gives a finite real part when integrating
`atanh(x)` from `2` to `oo`. On that ray its imaginary part is `-pi/2`
and its real part is `atanh(1/x)`, which is positive and asymptotic to
`1/x`. Thus the real part diverges logarithmically even though the
imaginary part diverges faster. sympy-Bela checks a component separately when
the dominant direction would otherwise conceal its divergence.

```python
import sympy

x = sympy.Symbol('x')
sympy.integrate(sympy.atanh(x), (x, 2, sympy.oo))
```
