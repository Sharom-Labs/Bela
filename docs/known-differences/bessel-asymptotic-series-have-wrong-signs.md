# Coefficient signs in modified Bessel asymptotic series

As `x -> oo`, with `c(k) = rf(1/2 - nu, k)*rf(1/2 + nu, k)/(2**k*factorial(k))`,

- `besseli(nu, x)` is `exp(x)/sqrt(2*pi*x)*(1 + c(1)/x + c(2)/x**2 + ...)`,
- `besselk(nu, x)` is `sqrt(pi/(2*x))*exp(-x)*(1 - c(1)/x + c(2)/x**2 - ...)`.

SymPy 1.14.0 uses `rf(nu - 1/2, k)` where the coefficients above use
`rf(1/2 - nu, k)`. `besselk(0, x).series(x, oo, 3)` starts with
`1 + 1/(8*x)`, but `besselk(0, 20)*exp(20)*sqrt(40/pi)` is 0.99393 < 1.
The modified Bessel equation confirms both signs independently: factoring out
`exp(±x)/sqrt(x)` leaves `v'' ± 2*v' + (1/4 - nu**2)*v/x**2 = 0`.
For `nu = 0` the coefficient of `1/x` is `+1/8` for `I` and `-1/8` for `K`.

The form used by `limit`, `exp(-x)*besseli(nu, x)`, also has the factor
`sqrt(pi/2)` of `besselk`, and its series looks at the order `nu` instead of
`x` to choose the expansion. With `nu = 0` it takes the one at 0, and
`limit(besseli(0, x)*exp(-x)*sqrt(x), x, oo)` doesn't finish. The limit is
`1/sqrt(2*pi)`.
