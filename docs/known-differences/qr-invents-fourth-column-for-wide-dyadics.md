# Orthonormal column counts in three-dimensional QR

Pinned SymPy 1.14.0:

```python
from sympy import Float, Matrix
A = Matrix([[0, Float(3)/8, 4, -2], [-4, 0, -3, -1], [3, -4, -3, 0]])
Q, R = A.QRdecomposition()
assert Q.shape == (3, 4)
assert R.shape == (4, 4)
```

`3/8` is an exact dyadic even though it enters as a `Float`. Expansion
of the first three columns gives `64 - (3/8)*21 = 449/8`, exactly.
The remaining column therefore lies in their span. A 3-by-4 matrix
cannot have four orthonormal columns: `rank(Q.H*Q) <= 3`, while
`rank(I_4) = 4`. This refutation does not depend on a tolerance or on a
particular choice of signs for the factors.

sympy-Bela used to disable its bounded minor witness whenever the input had
more than three columns, even though the witness only reads the selected
columns. It now permits those wide inputs and retains the same three-row
and selected-column bounds. The existing full-span path then computes the
remaining column's projection without normalizing a rounded zero residual.

Two additional pinned 1.14.0 examples in the same campaign return a
2-by-3 `Q`: `Matrix([[2,0,3],[-3,Float(1)/2,1]])` and
`Matrix([[3,3,3],[x,4,3]])` for an unconstrained `x`. In the first, the
prefix determinant is 1; in the second, the last two columns have
constant determinant -3. Their three-column outputs have the same exact
Gram-rank obstruction. Bela already returned two columns on these inputs.
