# A sum of two roots need not generate the splitting field

The pinned coefficient-domain tests use two distinct roots `r` and `s`
of `p(x) = x**3 + x + b`, with `b = 1` for `construct_domain` and `b = 3`
for `Poly`. They infer a common coefficient field and compare it to
`QQ.algebraic_field(r + s)`. That reference field cannot contain either
root.

Both cubics are irreducible by the rational root test. The third root is
`-r-s` by Vieta, so `QQ(r+s)` has degree three. If it contained `r` or
`s`, subtraction would put the other root in it too. But the discriminant
`-4 - 27*b**2` is not a rational square, so the splitting field of each
irreducible cubic has degree six.

sympy-Bela accepts both roots in `QQ.algebraic_field(r + 2*s)`. The adopted
suite tests compare domain inference with this explicit field, confirm
its degree is six, and check that the coefficient images satisfy `p`
exactly. The direct number-field regression also checks that trying to
coerce either root into the cubic field is rejected.
