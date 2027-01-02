# `combine_kronecker` rejects ordinary matrix summands

In SymPy 1.14, `combine_kronecker` can raise `TypeError` on a valid
matrix sum: after combining the Kronecker terms, it tries to add a Python
list containing the remaining terms. sympy-Bela instead constructs a matrix sum
of both sets of summands. Distributivity gives
`A ⊗ D + B ⊗ D + M = (A + B) ⊗ D + M`.

```python
from sympy import KroneckerProduct, MatrixSymbol
from sympy.matrices.expressions import combine_kronecker

A, B, D = (MatrixSymbol(name, 2, 2) for name in ("A", "B", "D"))
M = MatrixSymbol("M", 4, 4)
expr = KroneckerProduct(A, D) + KroneckerProduct(B, D) + M
combine_kronecker(expr)  # SymPy 1.14 raises TypeError
```

The Bela regression also checks that if neither slot is shared, both
Kronecker products and the ordinary summand are retained.

Replay input: [mixed Kronecker sum](../../tests/py/fuzz/document_seeds/combine-kronecker-rejects-ordinary-matrix-summands.json).
