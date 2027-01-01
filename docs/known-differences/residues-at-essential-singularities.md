# Residues at essential singularities

Verified on SymPy 1.14.0:

```python
from sympy import Symbol, exp, residue

z = Symbol("z")
try:
    residue(exp(1 / z), z, 0)
except NotImplementedError:
    pass
else:
    raise AssertionError
```

`exp(1/z) = 1 + 1/z + 1/(2*z**2) + ...`, so the residue is 1, which is the answer
here. SymPy's test expects the exception.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
