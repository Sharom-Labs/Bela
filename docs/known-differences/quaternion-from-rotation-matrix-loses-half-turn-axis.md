# `Quaternion.from_rotation_matrix` loses the axis of an exact half turn

With SymPy 1.14.0:

```python
from sympy import Matrix, Quaternion

M = Matrix([[0, -1, 0], [-1, 0, 0], [0, 0, -1]])
assert Quaternion.from_rotation_matrix(M).args == (0, 0, 0, 0)
```

This proper rotation fixes the line spanned by `(1, -1, 0)` and negates
its perpendicular plane. The equivalent unit quaternion has real part
zero and vector part `±(1, -1, 0)/sqrt(2)`. The zero quaternion cannot
represent this rotation. The old formula multiplies each vector magnitude
by the sign of a skew entry difference; all three differences are zero
for an exact half turn, irrespective of the direction of its axis.

sympy-Bela adopts a correction in both frontends for verified exact rational
half turns. Write `B = M + I`. For these rotations, `B = 2*u*u.T` for
a unit axis `u`. Choose a positive diagonal pivot `B[k,k]` and require
`B[k,k]*B[i,j] == B[i,k]*B[j,k]` exactly for every `i,j`. Together with
`trace(B) == 2`, this certifies the projector identity and lets us recover
`u` from `B[:,k]/sqrt(2*B[k,k])`, preserving relative signs. The branch
requires the exact determinant-one and trace-minus-one conditions; it
does not guess a half turn for floating-point or symbolic inputs.

The pinned witness and exact seeded rotations are checked in
[`test_quaternion_rotation_certificates.py`](../../tests/py/algebras/test_quaternion_rotation_certificates.py).
