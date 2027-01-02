# `charpoly` numerically orders symbolic block coefficients

With SymPy 1.14:

```python
x = Symbol('x')
Matrix([[x, sqrt(x)], [0, 1]]).charpoly(Symbol('lamda'))
# TypeError: cannot determine truth value of Relational: -x < -1
```

The matrix is triangular. Independently of either implementation,
`det(lamda*I-A) = (lamda-x)*(lamda-1)`, hence its characteristic polynomial
is `lamda**2 - (x+1)*lamda + x`. The square-root offdiagonal cannot alter
that determinant. Replacing it by `GoldenRatio` exhibits the same failure;
replacing it by `1` keeps the ordinary polynomial-domain control working.
There is no numerical ordering requirement on characteristic-polynomial
coefficients, and no undefined arithmetic in these witnesses.

The offdiagonal makes `Matrix.to_DM()` choose `EXRAW`. After computing the
strongly connected blocks' polynomials, `DomainMatrix._collect_factors`
calls `_sort_factors`, whose 1.14 coefficient key contains raw `Expr`
objects. Lexicographic list comparison then asks the truth of `-x < -1`.
Upstream [commit afb25b0d7](https://github.com/sympy/sympy/commit/afb25b0d7db12d0a3e327daafd15c7cbb520aaf7)
adds `Expr.sort_key()` to precisely that key path. Its separate repeated-root
multiplicity changes are not part of this correction.

sympy-Bela already computes the determinant polynomial. The two explicit
regression inputs are registered in `CHARPOLY_SORT_CORRECTIONS`, pinning
both the exception class and complete reviewed message; unexpected reference
drift fails closed. Dense/sparse mutable/immutable adapters compare complete
polynomials and independently check the determinant. Ordinary polynomial
domains and unreviewed inputs receive no correction. These are new missing
regressions, not edits of copied upstream tests, so `TEST_EDITS` is unchanged.
