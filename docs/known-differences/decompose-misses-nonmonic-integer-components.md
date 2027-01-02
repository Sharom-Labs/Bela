# `decompose` misses nonmonic integer components

SymPy 1.14.0 gives a one-component decomposition for this polynomial:

```python
from sympy import Symbol, decompose
x = Symbol('x')
f = 4*x**4 + 4*x**3 + x**2 + 1
assert decompose(f) == [f]
```

A nontrivial decomposition over the integers is `[x**2 + 1, 2*x**2 + x]`:
substitution and expansion give `f` exactly. The monic candidate
`x**2 + x/2` is not integral, but clearing its denominators produces the
primitive integer candidate. sympy-Bela checks that the outer component has
integer coefficients before accepting the result. The regression verifies
composition, not the reference library's one-component answer (T0510).
