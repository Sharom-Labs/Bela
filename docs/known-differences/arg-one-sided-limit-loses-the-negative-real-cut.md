# One-sided limits of `arg` on the negative real axis

SymPy 1.14.0 returns `pi` for both directions of this limit:

```python
from sympy import I, Symbol, arg, limit

x = Symbol('x', real=True)
f = arg(-1 + I*x)
print(limit(f, x, 0, dir='-'))
print(limit(f, x, 0, dir='+'))
```

The principal phase approaches `-pi` from the lower half-plane and `pi`
from the upper half-plane. The value at the endpoint is `pi`, but it is
not the left-hand limit. Moreover, for `x < 0`, the phase is
`-pi - atan(x)`, so `(f + pi)/x` tends to `-1`, not zero.

For a rational polynomial path with nonzero limiting real part, sympy-Bela
checks the first nonzero imaginary coefficient along the requested side.
It keeps the exact local arctangent expression, including the appropriate
multiple of π, so the phase's varying part remains available in larger
expressions. If the two one-sided limits disagree at such a crossing,
Bela leaves the two-sided limit unevaluated rather than returning the
value at the cut.
