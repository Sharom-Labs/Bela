# Spherical Bessel rewrites have the wrong sign or order

Verified on SymPy 1.14.0:

```python
from sympy import I, N, Symbol, hankel1, hn1, jn, sin, yn, besselj

nu = Symbol("nu", integer=True)
z = Symbol("z")
value = N(jn(nu, z).rewrite(besselj).subs({nu: 0, z: -1}))
assert abs(value + N(sin(1))) < 1e-10  # jn(0, -1) = sin(1)

value = N(hn1(nu, z).rewrite(hankel1).subs({nu: 0, z: 2}))
assert abs(value - N(jn(0, 2) + I * yn(0, 2))) > 0.3
```

`sqrt(pi/(2*z))` has the wrong sign for negative `z`, where `sqrt(1/z)` is
`-1/sqrt(z)`: the factor is `sqrt(pi/2)/sqrt(z)`. The rewrites of `hn1` and
`hn2` have the order `nu` instead of `nu + 1/2`, wrong for every `z`.

`yn(nu, z) = (-1)**(nu + 1)*jn(-nu - 1, z)` holds only for integer `nu`; the
rewrites between `jn`, `yn` and `bessely` that use it leave other orders alone.

Regression: `tests/py/calculus/test_branch_cuts_and_poles.py::test_spherical_bessel_functions_of_negative_numbers`.
