# The smallest singular value of a wide matrix is zero

Verified on SymPy 1.14.0:

```python
from sympy import Matrix

tall = Matrix([[1, 2], [3, 4], [5, 6]])
assert abs(tall.norm(-2).n() - 0.5143) < 1e-4
assert tall.T.norm(-2) == 0
```

`norm(-2)` is the smallest singular value, which a matrix shares with its
transpose. SymPy takes it from `A.H*A`, which for a matrix with more columns than
rows has zeros that are no singular values of `A`.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
