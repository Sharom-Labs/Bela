# Rational integration fails on numerators with algebraic coefficients

Rubi example 1.2.3.3 #33 exercises rational integration with a numerator
that has algebraic coefficients.

```python
>>> integrate((3 - 2*sqrt(3) + (sqrt(3) - 3)*x**4)/(1 - x**4 + x**8), x)
PolynomialError: 1/(-36944369544063775196667969536*_t**32 + ...) contains an element of the set of generators.
```

`ratint_logpart` (Lazard-Rioboo-Trager) computes the resultant of
`g` and `f - t*g'` in the `EX` domain, since `f` has `sqrt(3)` in its
coefficients. `EX`'s exact divisions in the subresultant sequence do not
cancel (they would cancel modulo `sqrt(3)**2 = 3`), so the resultant comes
out as a rational function of `t` and `Poly(res, t)` raises. A resultant
of polynomials is a polynomial, so this is a failure on valid input, not a
convention.

When `ratint` raises `PolynomialError`, sympy-Bela now writes the numerator as
`sum_j c_j*p_j(x)` with distinct non-rational constants `c_j` and
rational polynomials `p_j`, and, when the denominator is rational too,
returns `sum_j c_j*ratint(p_j/q)`, each term integrated over QQ
(`crates/bela-integrals/src/rationaltools.rs`). Any other input is tried
once more over the field of rational functions of its parameters, and
raises as before if that fails, too. The result for the integral above was checked at 600
real and complex points: largest relative error below `1e-40`.
