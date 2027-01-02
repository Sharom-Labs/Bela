# `factor` loses noncommutative terms

SymPy 1.14.0 factors a noncommutative sum with commuting symbols first, and
accepts a power as the result without a check:

```python
from sympy import *
A, B = symbols('A B', commutative=False)
factor(A*B - B*A + 1/A)       # SymPy: 1/A
factor(A**2 + 2*A*B + B**2)   # SymPy: (A + B)**2
```

`A*B - B*A` isn't 0 for noncommutative symbols, and `(A + B)**2` is
`A**2 + A*B + B*A + B**2`. sympy-Bela multiplies the power out and compares it with the
sum, as SymPy does for products. Both sums stay as they are. `factor_nc`,
`separatevars`, and `combsimp` have the same fault in SymPy.

Regression: `tests/py/simplify/test_noncommutative_values.py`.
