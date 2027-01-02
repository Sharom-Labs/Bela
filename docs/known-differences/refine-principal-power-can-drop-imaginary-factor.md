# `refine` can drop the imaginary factor of a principal square root

With SymPy 1.14.0:

```python
from sympy import Abs, I, Q, Symbol, refine, sqrt
x = Symbol('x')
e = sqrt(x**2)
assert refine(e, Q.imaginary(x)) == Abs(x)
assert e.subs(x, I) == I
assert Abs(x).subs(x, I) == 1
```

For nonzero real `t`, `x = I*t` meets the assumption. The inner power
is real but negative, so the principal square root is `I*abs(t)`, not
`abs(t)`. A 192-bit Arb evaluation of the original and returned forms
at `x=I` gives the disjoint singleton balls `I` and `1`. The same guard
is needed for a negative real base with an odd inner power, for example
`sqrt(x**3)` at `x=-4`.

The original nested-power rule used the inner power's realness as
permission to insert `Abs` around its base. sympy-Bela now also requires a
positive real base with real exponent, or a real base with even exponent,
before applying this particular rewrite. The real `sqrt(x**2)` control
still reduces to `Abs(x)`.

## An exponent whose double is integral can itself be integral

`ask(Q.imaginary(x**y), Q.negative(x) & Q.rational(y) & Q.integer(2*y))`
returns true in SymPy. For `x = -2, y = 1` the power equals `-2`, which
is real; for `y = 1/2` it equals `sqrt(2)*I`. Both satisfy the premises.
Bela leaves the result unknown unless parity distinguishes the two cases.
