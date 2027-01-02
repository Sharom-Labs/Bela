# Solveset of equal exponentials loses the complex periods

Verified on SymPy 1.14.0:

```python
from sympy import solveset, symbols
x, a = symbols('x a')
solveset(2**x - 3**x, x)  # {0}
solveset(a**x - 2**x, x)  # ConditionSet(x, Ne(a, 0), {0})
```

The numeric equation is `exp(x*log(3/2)) = 1`, whose complex solutions
are all `2*pi*I*n/log(3/2)` for integer `n`. Taking one logarithm loses
all but zero, which is the only real solution. For `a=2` the parameterized
equation is identically zero, so every point in the domain solves it.
sympy-Bela returns the periodic family for distinct positive bases and
keeps the original predicate where the parameter can change the answer.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_equal_exponentials_keep_every_complex_period_but_only_the_real_zero`.
