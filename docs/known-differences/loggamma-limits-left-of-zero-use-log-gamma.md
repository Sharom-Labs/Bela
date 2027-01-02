# Imaginary parts of `loggamma` limits at and left of zero

`loggamma(z)` is continuous from above on its cut, the negative axis, with
`loggamma(z) = loggamma(z + n) - log(z) - log(z + 1) - ... - log(z + n - 1)`.
It is not `log(gamma(z))`: at -1/2 it is `1.2655 - 3.1416*I`, while
`log(gamma(-1/2))` is `1.2655 + 3.1416*I`.

SymPy 1.14.0 uses `log(gamma(z))` near the poles and at other negative
points, so `limit(loggamma(x), x, -Rational(1, 2))` is `log(2*sqrt(pi)) + I*pi`,
and `series(loggamma(x), x, 0, 2, dir="-")` starts with `I*pi`. sympy-Bela uses the
shifted form.
