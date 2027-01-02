# `resultant` loses the sign after swapping two odd degrees

Pinned SymPy 1.14.0:

```python
from sympy import Matrix, Poly, Symbol, resultant
x = Symbol('x')
f, g = x, x**3 + 1
assert resultant(f, g, x) == -1
assert Poly(f, x).resultant(Poly(g, x), includePRS=True)[0] == -1
assert Matrix([[1, 0, 0, 0], [0, 1, 0, 0],
               [0, 0, 1, 0], [1, 0, 0, 1]]).det() == 1
```

The ordered Sylvester determinant is `1` (equivalently, evaluate `g`
at the root of `f`). Sorting the degrees swaps two row blocks; the
required correction is `(-1)**(deg(f)*deg(g))`. sympy-Bela restores the scalar
sign for dense and CRT paths without changing the descending-degree PRS.

The same defect occurs below `Poly.resultant`, in these dense APIs:

```python
from sympy import ZZ
from sympy.polys.euclidtools import (
    dup_prs_resultant, dup_resultant, dmp_prs_resultant, dmp_resultant,
)
f, g = [1, 0], [1, 0, 0, 1]
assert dup_resultant(f, g, ZZ) == -1
assert dup_prs_resultant(f, g, ZZ) == (-1, [g, f, [-1]])
assert dmp_resultant(f, g, 0, ZZ) == -1
assert dmp_prs_resultant(f, g, 0, ZZ) == (-1, [g, f, [-1]])
f, g = [[1], []], [[1], [], [], [1, 0]]  # x and x**3 + y
assert dmp_resultant(f, g, 1, ZZ) == [-1, 0]
assert dmp_prs_resultant(f, g, 1, ZZ) == ([-1, 0], [g, f, [[-1, 0]]])
```

The correct results are `1` and `y`: in both examples the first argument
is monic linear, so substitute its root `x = 0` in the second argument.
For the vector `f = 291*x - 937`, `g = 977*x**3 - 2*x + 9`, the same
formula is `291**3 * g(937/291) = 803798930426`. The corrected dense
vectors use an independent ordered Sylvester determinant over `ZZ` and
`QQ`. Other coefficient rings use exact row-block parity on the pinned
scalar before serialization, preserving the PRS and any rounding.

A field norm instead places the modulus first: `Res_a(m(a), F(a, X))`.
That is why `lift` and `sqf_norm` of `x + a` for `a**3 = 2` still return
`x**3 + 2`. Internal minimal-polynomial elimination and root-power
polynomials retain their historical representatives up to units, without
changing the sign of the public ordered resultant.
