# Symmetric Cholesky and LDL produce non-factors after a zero pivot

Pinned SymPy 1.14.0, exact integers, explicitly selecting the symmetric
(non-positive-definite) path:

```python
from sympy import Matrix, diag, nan, zoo
A = diag(0, 1)
assert nan in A.cholesky(hermitian=False)
L, D = A.LDLdecomposition(hermitian=False)
assert nan in L and nan in D
assert A == A * A.T  # valid lower factor: L = diag(0, 1)
assert A == Matrix.eye(2) * A * Matrix.eye(2).T  # valid unit LDL
B = Matrix([[0, 1], [1, 0]])
assert B.cholesky(hermitian=False)[1, 0] is zoo
assert B.LDLdecomposition(hermitian=False)[1][1, 1] is nan
```

In both recurrences the off-diagonal equation is `pivot * l[i,j] = residual`
after subtracting previous columns' contributions. When both sides are
zero, choosing `l[i,j] = 0` satisfies the equation and contributes zero
later; dividing instead produces `nan` and invalidates reconstruction.
This also applies to a zero Schur-complement pivot in the middle, e.g.
`Matrix([[1,1,1],[1,1,1],[1,1,4]])`, including sparse factorization.

If the pivot is zero and the residual is a nonzero exact number, there
is no solution in this scalar-pivot order. For `B`, the first pivot must
be zero, so either reconstruction would force `B[1,0] = 0`, contrary to
`B[1,0] = 1`. sympy-Bela reports this obstruction rather than returning
non-factors. It does not silently pivot, return a block LDL, or relax
positive-definiteness checks in the Hermitian path.

## Inversion modulo one

For `M.inv_mod(1)`, all entries in `Z/1Z` are zero, and the identity
matrix is the zero matrix since `1 = 0` in this ring. The sole square
matrix of the given shape is its own inverse. Bela returns that matrix
instead of the upstream `IndexError`.
