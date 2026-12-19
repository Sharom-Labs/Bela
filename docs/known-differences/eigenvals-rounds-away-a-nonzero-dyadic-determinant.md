# Eigenvalue construction rounds away a nonzero dyadic determinant

Pinned SymPy 1.14.0 returns zero with multiplicity two here:

```python
from sympy import Float, Matrix, Symbol
x = Symbol('x')
a = Matrix([[Float(4096, 5), 4095, 0], [4097, 4096, 0], [x, 0, 0]])
assert a.eigenvals()[0] == 2  # wrong
```

The stored Float represents 4096 exactly. The top-left block has trace
8192 and determinant `4096**2 - 4095*4097 = 1`. Its roots are
`4096 ± sqrt(4096**2 - 1)`, both nonzero. The separate bottom block
contributes the only zero eigenvalue. The symbolic corner keeps the
call on the characteristic-polynomial path, where low-precision
coefficient arithmetic loses the determinant before root finding.

Seed 877 refuted all three pre-fix backends with the same exact
multiplicity check. The replay descriptor is
`tests/py/matrices/data/eigenvals_dyadic_false_zero_hunt4.json`.
