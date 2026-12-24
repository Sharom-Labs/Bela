# Elliptic integrals on a branch cut

`elliptic_f(z, m)`, `elliptic_e(z, m)`, and `elliptic_pi(n, z, m)` have branch
cuts where `1 - m*sin(z)**2` (for `elliptic_pi` also `1 - n*sin(z)**2`) is a
negative real number. That is so for `z = asin(s)` with a real `s > 1` and
`m > 1`, and for `z = pi + I*y` with a negative `m` and a large `y`. SymPy 1.14.0
rounds `z` and gets the value of either side, depending on the number of digits:

```python
elliptic_f(asin(Rational(1229, 1000)), Rational(25, 3)).evalf(15)
```

bela finds from the exact argument that it is on the cut, and gives the same
value at every precision: that of the side where `1 - m*sin(z)**2` is above
the negative real axis, as for the principal root. So

- `f(-z, m) = -f(z, m)` and `f(z + k*pi, m) = f(z, m) + 2*k*f(pi/2, m)` also hold
  on the cuts, and
- for `z = asin(s)` the value is the integral along the straight path from 0.

Mathematica has the same values for `EllipticF` and `EllipticE`. For
`EllipticPi` it has them at `z = asin(s)` if `1 - n*sin(z)**2` is positive.
Elsewhere on its cuts it often has a value of neither side: the mean of both if
`1 - n*sin(z)**2` is negative, and another one at `z = pi/2 + I*y` with `m > 1`.

If bela can't find out whether an argument is on the cut or beside it, the value
is printed without digits (`0.e+0`).
