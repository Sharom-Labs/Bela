# Definite integrals take a value from another branch

SymPy 1.14.0 doesn't check the value it gets from an antiderivative or a Meijer
G-function, and some belong to another branch or miss a jump:

- `integrate((x**a - 1)/log(x), (x, 0, 1))` is `log(a + 1) + I*pi` in SymPy. The
  integrand is real for a real `a`, and the value is `log(a + 1)`.
- `integrate(x**Rational(1, 3)*exp(x), (x, -3, -1))` is the complex conjugate of
  the integral of the principal cube root.
- `integrate(diff(1/sqrt(1 + 1/x**2)/(1 + x**2), x), (x, -1, oo))` is `sqrt(2)/4`,
  with the wrong sign.
- `integrate(1/(x - I), (x, -oo, 0))` is `-oo - I*pi/2`. The imaginary part of
  the integrand is positive, and its integral is `pi/2`.
- `integrate(1/(x*(x**2 + 1)), (x, -oo, 0))` is `-oo - I*pi`. The integrand is
  real, and the integral is `-oo`.
- `integrate(n**Rational(1, 3)*exp(n), n)` for a negative symbol `n` is an
  antiderivative of the conjugate of the integrand, so that all differences of
  its values are wrong.

sympy-Bela compares the value with a numeric quadrature, for sample values of the
parameters that agree with their assumptions. Where these clearly differ at each
sample that decides anything, it tries again without Meijer G-functions, with
`-x` for a negative `x`, from one singular point of the integrand to the next,
and for positive parameters. A value found so must agree with the quadrature at
all samples. If there is none, the integral stays unevaluated. Beside an infinite
real part, the imaginary part is integrated by itself. An indefinite integral in
a real symbol is compared with the integrand on the line, also where that is a
branch cut.

The quadrature has no result for an integral that diverges, oscillates, or
converges slowly, and then the value is kept. It is also kept with
`conds='none'`, which asks for a value without the conditions it needs.
