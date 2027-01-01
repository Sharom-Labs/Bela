# Powers and slices of matrices of symbolic size

Verified on SymPy 1.14.0:

```python
from sympy import Identity, MatPow, MatrixSymbol, OneMatrix, Symbol, ZeroMatrix, eye

k = Symbol("k", integer=True)
zero = ZeroMatrix(2, 2)
assert MatPow(zero, 0).doit() == Identity(2)
assert MatPow(zero, k).doit() == zero

ones = OneMatrix(2, 2)
power = MatPow(ones, k).doit().subs(k, 0).doit()
assert power.as_explicit() != eye(2)

assert MatrixSymbol("X", 3, 3)[::2, ::2].shape == (1, 1)
assert len(range(3)[::2]) == 2
```

A matrix to the power 0 is the identity, so the power of a zero matrix, or of a
matrix of ones, with an integer exponent of unknown sign stays as it is. With a
positive exponent both have SymPy's value.

Every second row of three rows are two rows, the first and the last. The number
of rows of a slice is rounded up: `ceiling(n/2)`, not `floor(n/2)`. SymPy's tests
of generated Julia and Octave code assign every third column of seven, which
are three, to a matrix with two.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
