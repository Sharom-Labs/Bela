# Strict comparisons with infinity must retain the endpoint

An extended-real symbol may be finite or infinite. In particular, its absolute
value is strictly less than positive infinity only when the symbol is finite.

```python
from sympy import Abs, Symbol, false, oo, true

y = Symbol("y", extended_real=True)
comparison = Abs(y) < oo
assert comparison.subs(y, 0) == true
assert comparison.subs(y, oo) == false
```

SymPy 1.14 returns `True` before substitution. sympy-Bela retains the comparison
until it can rule out equality with the endpoint or prove that equality.
