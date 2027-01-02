# Matrix assumptions ignore shape, order and the adjoint

In SymPy 1.14.0, `ask(Q.symmetric(A*B), Q.symmetric(A) & Q.symmetric(B))`
answers true for square matrix symbols. For `A = [[1,1],[1,2]]` and
`B = diag(2,1)`, the product is not symmetric: transposition reverses order.
Likewise, positive definiteness of both factors does not suffice: for
`A = [[1,2],[2,5]]`, `B = [[10,-3],[-3,1]]`, the product has a negative
second diagonal entry. Even `X*Z*X` is not necessarily positive definite:
`X = [[1,-2],[2,1]]` and `Z = I` have positive real quadratic forms, but
`X*Z*X` has diagonal entries -3. This is not a congruence unless the left
factor is the adjoint (or the transpose over real entries).

For a 2-by-3 `R` and a 3-by-2 `T`, both of full rank, `T*R` can never be
full rank (its rank is at most 2), and `R*T` can be invertible or singular.
A symbolic scalar multiplying an invertible matrix can be zero. A scalar
or matrix factor outside an entry domain may be annihilated by zero, so
non-membership does not follow from a single factor.

For unitary `U = [[0,I],[1,0]]`, the inverse is `U.H`, not the entrywise
conjugate; `U.conjugate()*U` is not the identity. The orthogonal swap
matrix has determinant -1, not +1. Over complex entries orthogonality
(`A.T*A = I`) does not imply unitarity (`A.H*A = I`): take
`A = [[5/4,3*I/4],[-3*I/4,5/4]]`.

A principal submatrix of an invertible, orthogonal, or unitary matrix need not
have that property: the first entry of `[[0,1],[1,0]]` is 0. SymPy answers true
for `ask(Q.invertible(X[1:3, 1:3]), Q.invertible(X))`; sympy-Bela leaves it open.

Bela uses transpose for orthogonal cancellation and the adjoint for
unitary cancellation. Its inference checks shape and scalar conditions
and leaves undecided cases alone. Public reference fact tables still
report the original table; inference does not use its invalid clauses.
