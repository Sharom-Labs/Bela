# Reciprocal binomial solution set loses the zero-offset case

Pinned SymPy 1.14.0 returns a set containing `nan` and `zoo` after
specializing this solution set:

```python
from sympy import S, Symbol, solveset

x = Symbol('x')
z = Symbol('z')
roots = solveset(z + 3 + x**(-6), x)
assert roots.subs(z, -3) == S.EmptySet
```

At `z=-3` the equation is `x**(-6) = 0`, which has no finite complex
solutions. At nonzero `z+3`, multiplying by `x**6` gives
`x**6 = -1/(z+3)`; its nonzero roots are all solutions. Seed 883
reproduced the bug for historical record `:691` and its degree-nine
mutation. sympy-Bela now guards the finite-root formula with `Ne(z+3, 0)`.
The [regression](../../tests/py/solvers/solveset/test_solveset_zero_fibers.py)
checks both the zero and a nonzero offset.

The documentation seed also mutates `3` to `18446744073709551617`.
Specializing `z` to the negative of that integer gives the same empty
solution set, and still refutes the reference.
