# `sqf_list` can return a repeated factor as square-free over GF(p)

Pinned SymPy 1.14.0:

```python
from sympy import Poly, Symbol, sqf, sqf_list
x = Symbol('x')
f = (x - 1)*(x + 2)
assert sqf_list(f, x, modulus=3) == (1, [(x**2 + x + 1, 1)])
assert sqf(f, x, modulus=3) == x**2 + x + 1
assert Poly(f, x, modulus=3).sqf_list()[1] == [(Poly(x-1, x, modulus=3), 2)]
```

Both linear factors reduce to `x-1` modulo 3. The expression-level
routine decomposes the factors separately, then multiplies factors of
the same multiplicity into one block. The block has a nontrivial gcd
with its derivative. sympy-Bela detects overlap and recomputes the
square-free decomposition on the whole univariate modular polynomial.
