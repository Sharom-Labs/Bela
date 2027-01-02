# Equal polynomials and fractions compare as unequal

In SymPy 1.14.0 equal elements of some domains compare as unequal:

- `(2*A)/(2*B) == A/B` is `False` in `field("A,B", GF(7))`, and over an algebraic
  field, because the factor 2 is not cancelled.
- `(X**2 + 1).diff(X) == 0` is `False` in `ring("X,Y", GF(2))`: a term with the
  coefficient 0 is kept.
- For `p = Poly(x*y + x + z**2, x, y, z, modulus=2)`, `p*p` is not equal to
  the polynomial with the same terms, since it contains a zero in another form.

sympy-Bela makes the denominator of such a fraction monic, and keeps no zero terms.
