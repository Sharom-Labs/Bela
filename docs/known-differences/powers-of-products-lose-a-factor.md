# Powers of products with an exponential lose a factor

SymPy 1.14.0 writes `b**e` as a power of another base where `log(b)` contains a
logarithm or a power. It takes the first term of `log(b)` for all of it:

```python
from sympy import *
x, y = symbols('x y')
simplify((x**2*exp(sqrt(2)))**y)   # SymPy: 2**(y/2)
powdenest(((x + 1)*exp(sqrt(3)))**y)   # SymPy: 3**(y/2)
```

The base is `x**2*exp(sqrt(2))`, whose logarithm is `2*log(x) + sqrt(2)`, and
`sqrt(2)` is not the logarithm of 2. sympy-Bela uses the step only if `log(b)` is a single
logarithm. An atomic `log(b)`, which has no parts at all, raises `IndexError` in SymPy,
as in `limit(besseli(m, sin(x)*tan(12)), x, -oo)`, and is left alone in Bela.

Regression: `tests/py/simplify/powsimp/test_powers_keep_their_base.py`.
