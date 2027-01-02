# Matrix-to-density conversion omits unit eigenvector scaling

SymPy 1.14.0's `physics.quantum.qubit.matrix_to_density` uses the vectors
returned by `Matrix.eigenvects()` as quantum states without normalizing them.
An eigensolver returns a basis of each eigenspace, not unit vectors. The
spectral density formula requires unit vectors, or division of each outer
product by the vector's squared norm.

Exact independent witnesses:

```python
from sympy import Matrix
from sympy.physics.quantum import represent
from sympy.physics.quantum.qubit import matrix_to_density
for sign in (1, -1):
    rho = Matrix([[1, sign], [sign, 1]]) / 2
    assert rho.H == rho and rho*rho == rho and rho.trace() == 1
    print(represent(matrix_to_density(rho)))
```

SymPy returns `Matrix([[1, sign], [sign, 1]])`, twice the input, of trace two.
These are valid trace-one Hermitian projectors, so this is not a convention
about arbitrary non-density input. The unique occupied eigenspace is spanned
by `(sign, 1)` with eigenvalue one; its unit vector is `(sign, 1)/sqrt(2)`.
The outer product therefore has entries `1/2, sign/2, sign/2, 1/2`, proving
the expected result without relying on sympy-Bela.

Bela orthonormalizes each nonzero-eigenvalue eigenspace before constructing
its Qubit states, both in the shared public composition and in the core density
kernel used by other operations. Zero-weight states remain omitted.

Normalization alone is insufficient for a degenerate eigenspace. For
`rho = (eye(4) - ones(4)/4)/3`, the eigenvalue 1/3 has basis vectors
`(-e0+e1), (-e0+e2), (-e0+e3)`, which are not orthogonal. Dividing each by
sqrt(2) fixes the trace but still gives the wrong operator. Gram-Schmidt gives
an orthonormal basis of their common eigenspace, so its summed outer products
are exactly `eye(4) - ones(4)/4`, independently of basis choice. A separate
regression checks this four-dimensional physical density and both native
paths, preventing the narrower normalization-only repair.

`tests/py/physics/quantum/density/test_density.py::test_matrix_to_density_reconstructs_the_density`
checks the Bela result against an exact oracle: reconstruction and trace one. The native reference correction table accepts only the three
literal matrices and exact original density strings. The two rank-one state
strings follow from `(sign*|0> + |1>)/sqrt(2)`; the degenerate witness uses
orthonormal coordinate vectors `(-1,1,0,0)/sqrt(2)`,
`(-1,-1,2,0)/sqrt(6)`, and `(-1,-1,-1,3)/sqrt(12)`, each of weight 1/3.

Seed 883 also tried the unbalanced unit states `(3, ±4)/5`. Their input
projectors have entry `(0, 0)` equal to `9/25`; pinned SymPy reconstructs
`9/16` from the unnormalized eigensolver basis. Both Bela interfaces
passed exact reconstruction checks for both signs.

Three-backend replay seed: `tests/py/fuzz/document_seeds/matrix-to-density-unit-eigenvectors.json`.
