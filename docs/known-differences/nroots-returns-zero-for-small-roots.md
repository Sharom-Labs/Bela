# `nroots` returns zero for small roots

SymPy 1.14 returns `[0, 0]` for the roots `1.0e-20` and `-1.0e-20`:

```python
from sympy import Rational, nroots, symbols

x = symbols("x")
nroots(x**2 - Rational(1, 10**40))
```

The iteration stops at an absolute error, and roots below it are replaced with
zero. sympy-Bela computes the digits relative to each root if one is small.
