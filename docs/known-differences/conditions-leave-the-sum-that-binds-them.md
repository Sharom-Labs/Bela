# Conditions leave the sum or integral that binds their variable

Pinned SymPy 1.14.0 folds a `Piecewise` out of an integral or a sum even if its
condition has the variable that the integral or the sum binds:

```python
from sympy import Symbol, integrate, sin, summation, symbols
x, n = symbols('x n')
N = Symbol('N', integer=True)
integrate(integrate(summation(sin(n*x), (n, 1, N)), x), x)
# Piecewise((Sum(Piecewise((-sin(n*x)/n**2, Ne(n, 0)), (-x/n, True)), (n, 1, N)),
#            (n > -oo) & (n < oo) & Ne(n, 0)), (0, True))
```

The sum runs over `n`, so its value can't depend on an `n` outside of it. This
answer does: for `n = 0` it is 0, whatever `x` and `N` are. sympy-Bela keeps the
condition inside of the sum:

```python
Sum(Piecewise((-sin(n*x)/n**2, Ne(n, 0)), (0, True)), (n, 1, N))
```

For `N = 2` that is `-sin(x) - sin(2*x)/4`, whose second derivative is
`sin(x) + sin(2*x)`. The same holds for `piecewise_fold`, `simplify`, and double
integrals of functions with a jump.

Regression: `tests/py/integrals/integrals/test_order_of_integration.py`.
