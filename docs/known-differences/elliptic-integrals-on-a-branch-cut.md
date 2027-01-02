# Elliptic integrals on a branch cut

`elliptic_f(z, m)`, `elliptic_e(z, m)`, and `elliptic_pi(n, z, m)` have branch
cuts where `1 - m*sin(z)**2` (for `elliptic_pi` also `1 - n*sin(z)**2`) is a
negative real number. That is so for `z = asin(s)` with a real `s > 1` and
`m > 1`, and for `z = pi + I*y` with a negative `m` and a large `y`. SymPy 1.14.0
rounds `z` and gets the value of either side, depending on the number of digits:

```python
elliptic_f(asin(Rational(1229, 1000)), Rational(25, 3)).evalf(15)
```

sympy-Bela finds from the exact argument that it is on the cut, and gives the same
value at every precision: that of the side where `1 - m*sin(z)**2` is above
the negative real axis, as for the principal root. So

- `f(-z, m) = -f(z, m)` and `f(z + k*pi, m) = f(z, m) + 2*k*f(pi/2, m)` also hold
  on the cuts, and
- for `z = asin(s)` the value is the integral along the straight path from 0.

Mathematica has the same values for `EllipticF` and `EllipticE`. For
`EllipticPi` it has them at `z = asin(s)` if `1 - n*sin(z)**2` is positive.
Elsewhere on its cuts it often has a value of neither side: the mean of both if
`1 - n*sin(z)**2` is negative, and another one at `z = pi/2 + I*y` with `m > 1`.

If Bela can't find out whether an argument is on the cut or beside it, the value
is printed without digits (`0.e+0`).

## In antiderivatives

Many integrals of square roots have elliptic integrals in their answer. For some
signs of the parameters, the amplitude is on a branch cut along a whole interval
of the variable. Evaluate such an answer with `N` or `evalf`:

```python
from sympy_bela.sympy import N, integrate, sqrt, symbols

a, b, c, d, x = symbols("a b c d x")
primitive = integrate(sqrt(a + b*x**2)/sqrt(c + d*x**2), x)
F = primitive.subs({a: 1, b: -2, c: 1, d: 1})
N(F.subs(x, 3) - F.subs(x, 2))  # 1.25424602951323*I, which is right
```

`N` finds from the exact arguments that they are on the cut. Functions that get
rounded arguments can't, and take either side by chance. That is so for mpmath and
SciPy, and for `lambdify` with one of them: with mpmath, `lambdify(x, F)` gives
`1.18809979882708*I` for the same difference, without a warning.

A value without digits (`0.e+0`) isn't zero. `float` and `complex` drop that mark,
so look at the value itself first.

With the numbers put in before the integration, a definite integral is checked for
jumps between its limits: `integrate(f.subs(...), (x, 2, 3))` is right or stays
unevaluated.
