# `cse` names noncommutative parts with commutative symbols

In SymPy 1.14.0, `cse` replaces a noncommutative part by an ordinary symbol, which
changes places with the other factors:

```python
from sympy import *
A, B = symbols('A B', commutative=False)
cse(A**-1*B**-1*A**-1)   # SymPy: ([(x0, 1/A)], [x0**2*B**(-1)])
```

Put back, that is `A**(-2)*B**(-1)`, another value. In sympy-Bela the symbol of a
noncommutative part is noncommutative, with the same name, and the result here is
`x0*B**(-1)*x0`.

Regression: `tests/py/simplify/test_noncommutative_cse.py`.
