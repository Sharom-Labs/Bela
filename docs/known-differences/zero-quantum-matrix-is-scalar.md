# The zero quantum matrix is scalar

SymPy 1.14.0 returns `False` for this exact witness (Python 3.14):

```python
from sympy import zeros
from sympy.physics.quantum.gate import UGate
from sympy.physics.quantum.identitysearch import is_scalar_nonsparse_matrix
is_scalar_nonsparse_matrix((UGate((0,), zeros(2)),), 1, False)
```

The independent answer is `True`: the matrix is exactly `0 * eye(2)`.
Requiring the identity instead correctly returns `False`. The source tests
`trace(matrix)/matrix[0] == 2**nqubits`; the all-zero matrix yields `0/0`,
which is undefined rather than evidence that the matrix is nonscalar.

sympy-Bela keeps the source call order and fixes this concrete matrix case when
identity-only is false. Its existing closed quantum helper gets the same
correction, so composition through reducibility and random searches agrees
across adapters. No generic exception or tolerance change is introduced.

Regression evidence:

- `tests/py/physics/quantum/identitysearch/test_identitysearch.py::test_zero_matrix_is_zero_times_identity`
  verifies zero-times-identity, and checks the identity-only distinction.
- `just/_native_cases_data/scalar_matrix97.py` supplies the real UGate and
  matrix through both adapters, including generated standalone C.
- `just/_native_reference_corrections/scalar_matrix97.py` permits only that
  exact witness and fails closed if the reference result changes.

Three-backend replay seed: `tests/py/fuzz/document_seeds/zero-quantum-matrix-is-scalar.json`.
