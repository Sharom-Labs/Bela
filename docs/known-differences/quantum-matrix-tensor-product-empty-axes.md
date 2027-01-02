# Quantum matrix tensor products fail on empty axes

SymPy 1.14.0's `physics.quantum.matrixutils.matrix_tensor_product` delegates to
`matrix_kronecker_product`, whose row loop assumes a first row and first entry.
This is not a restriction on the mathematical operation: an m-by-n matrix and
p-by-q matrix have an mp-by-nq tensor product. With an empty axis there are no
entries to compute; the dimensions still determine a unique empty matrix.

Exact witnesses (Python 3.14, SymPy 1.14.0):

```python
from sympy import zeros, eye
from sympy.physics.quantum.matrixutils import matrix_tensor_product
matrix_tensor_product(zeros(0, 0), eye(2))
matrix_tensor_product(zeros(0, 2), eye(2))
matrix_tensor_product(zeros(2, 0), eye(2))
```

The first two raise `UnboundLocalError: cannot access local variable 'next'
where it is not associated with a value`; the third raises `IndexError: list
index out of range`. In the source row loop, zero rows leave `next` unset;
zero columns still attempt `mat[i*cols]`.

Independent expected results are respectively matrices of shape `(0, 0)`,
`(0, 4)`, and `(4, 0)`, each with no entries. These follow directly from the
product dimension rule, not from either program's observed output. sympy-Bela uses
the native explicit-matrix tensor kernel and returns these results instead
of reproducing the exceptions.

Evidence and regression checks:

- `tests/py/physics/quantum/matrixutils/test_matrix_tensor_product.py::test_empty_axis_product_is_empty`
  checks corrected dimensions, empty entries, and mutability.
- `just/_native_reference_corrections/matrix_tensor93.py` accepts only these
  exact arguments and exact wrong reference results.
- `just/_native_cases_data/matrix_tensor93.py` runs the same real matrices
  through the Python adapter and generated standalone C client.
