# A finite Meijer G at unity can evaluate to `nan`

```python
from sympy import Rational, meijerg
h = Rational(1, 2)
print(meijerg(((h, 1, 1), ()), ((h, 1), (0,)), 1).evalf(25))  # nan
```

For positive `z` the Meijer G in this example is `2*pi*log(1 + sqrt(z))`.
In its Mellin–Barnes integral, the gamma reflection and recurrence formulas
reduce the kernel multiplying `z**s` to `2*pi**2/(s*sin(2*pi*s))`, on
`0 < Re(s) < 1/2`. This is the kernel of the stated logarithm. At unity,
the individual hypergeometric residue series diverge; their combination
does not. sympy-Bela evaluates the combined form on the positive real axis.

Independently, the integral from 0 to infinity of `log(1+x**2)/(1+x**2)`
produces half this Meijer G at unity. Substituting `x = tan(t)` gives the
integral of `-2*log(cos(t))` from 0 to `pi/2`, which is `pi*log(2)` by the
sine double-angle formula. It is approximately `2.177586090303602130500689`.
