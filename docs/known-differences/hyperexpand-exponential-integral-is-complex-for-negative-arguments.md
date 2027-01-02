# hyperexpand gives a real series a complex value for negative arguments

Verified on SymPy 1.14.0:

```python
from sympy import *
x = symbols('x')
f = hyperexpand(hyper((1, 1), (2, 2), x))   # (-log(x) + Ei(x))/x - EulerGamma/x
N(f.subs(x, -1))                            # 0.796599599297053 + 3.14159265358979*I
N(hyper((1, 1), (2, 2), -1))                # 0.796599599297053
```

`Ei(x)` is real for a negative `x`, where `log(x)` has the imaginary part
`pi`, so their difference is not the entire function that the series
defines. The same holds for sums such as
`Sum(x**k/(k*factorial(k)), (k, 1, oo))`. `Chi(x)` has the jump of `log(x)`,
so sympy-Bela writes `Shi(x) + Chi(x)` for `Ei(x)` in these results, unless `x`
is known to be positive or not real.

Regression: `tests/py/simplify/test_hyperexpand_exponential_integral.py`.
