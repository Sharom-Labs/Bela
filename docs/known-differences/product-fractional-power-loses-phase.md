# A finite product moves a principal power across its branch cut

For positive integer symbols `k, n`, pinned SymPy 1.14.0 computes
`product((-k - 1)**Rational(3, 2), (k, 1, n))` by taking the
product of the bases and then raising it to the `3/2` power. At `n=2`
this gives `6*sqrt(6)`. The actual factors are `-2*sqrt(2)*I` and
`-3*sqrt(3)*I`; their product is `-6*sqrt(6)`.

The shortcut is valid for integer exponents or provably positive
bases. Otherwise sympy-Bela keeps the symbolic product instead of losing
phase information; finite specialization then evaluates the original
factors. This applies to both `product` and `Product.doit`.

The [pinned black-box regression](../../tests/py/concrete/test_sums_products.py) (`test_product_keeps_principal_power_phase`)
checks the old positive answer and the exact correction separately.
[`sympy_adoptions.py`](../../just/reference/sympy_adoptions.py) adds the
corrected specialization to the upstream product-power dialect guard.
