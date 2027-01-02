# Definite integrals subtract across jumps and poles

SymPy 1.14.0 evaluates many definite integrals as `F(b) - F(a)` although the
antiderivative `F` jumps, or is infinite, between the ends.

- `integrate(1/(2 + I*cos(x)), (x, 0, 2*pi))` is 0 in SymPy. The half-angle
  logarithms wind around the origin once; the value is `2*pi/sqrt(5)`.
- `integrate((x**2 - 2)**Rational(1, 3), (x, 0, 3))` uses a `hyper` beyond
  its branch point `x = sqrt(2)`, where the real part of the answer no longer
  belongs to the principal cube root.
- `integrate(exp(x)/x, (x, -1, 1))` is `Ei(1) - Ei(-1)`, the principal value.
  The integral diverges on both sides of 0.
- `integrate(x*Heaviside(x - 1), (x, -3, 2))` is wrong because the Meijer G
  antiderivative has a polar variable, which loses the sign of `x`.

sympy-Bela follows the logarithms, powers and inverse tangents of `F` along the
interval with rigorous complex rectangles, and adds the whole turns to the
exact answer. A polynomial times a power of a binomial is split at the zeros
of the binomial. A pole inside the interval gives an infinite or undefined
value, and an integral that can't be decided stays unevaluated. Products with
a `Heaviside` of a linear argument are integrated as
`(G(x) - G(x0))*Heaviside(a*x + b)`, with `G` an antiderivative of the other
factor and `x0` the step.

A pole can also lie between the ends for some values of a parameter only. SymPy's
`integrate(1/(x**2 + a), (x, 0, 1))` has no condition, and gives a complex number
at `a = -1/2`, where the integral diverges. For numeric ends Bela solves the
denominator for the parameter, and the closed form holds for `a` outside
`[-1, 0]`: `(0 < re(a)) | (re(a) < -1) | Ne(im(a), 0)`. A single value at which only
the form fails gets a piece of its own: the integral of `1/(a*x**2 + 1)` is 1 at
`a = 0`, where SymPy's form is `nan`. With a symbol for an end, both give the value
for ends with no singularity between them.

The variable-rigidity beam test also pins a Meijer G representation of the
integral of `x*Heaviside(x - 4)`. Its Mellin transform, in the scale variable
`z = x/4`, is `Gamma(2-s)*Gamma(-s)/(Gamma(3-s)*Gamma(1-s)) = 1/(s*(s-2))`.
This is the Mellin transform of `(1 - z**(-2))/2` on `z >= 1`, zero below
(`re(s) < 0`). The function is continuous at `z = 1` with value zero.
Thus the pinned `x**2*G(x/4)` term with its lower branch is exactly
`(x**2 - 16)*Heaviside(x - 4)/2` on the positive axis. The load-end correction
and the linear singularity term both vanish on the entire closed span
`[0, 4]`. Both deflections are `5*x**2/E` there; the guard difference is
representation, not a change to the beam solution.
