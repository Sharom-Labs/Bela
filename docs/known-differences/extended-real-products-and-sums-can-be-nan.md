# `is_extended_real` is true for products and sums that can be `nan`

Pinned SymPy 1.14.0 calls a product or a sum of extended reals extended real
whatever the operands:

```python
from sympy import Symbol, nan, oo

r = Symbol("r", real=True)
assert (r * oo).is_extended_real is True
assert (r * oo).subs(r, 0) is nan

p = Symbol("p", extended_positive=True, infinite=True)
n = Symbol("n", extended_negative=True, infinite=True)
assert (p + n).is_extended_real is True
assert p.subs(p, oo) + n.subs(n, -oo) is nan
```

`0*oo` and `oo - oo` are `nan`, and `nan` is not extended real. The factor
that may be zero and the factor that may be infinite must be different ones:
`-x` is extended real for every extended real `x`.

sympy-Bela answers `None` unless the facts exclude `nan`. A product is extended
real when no factor that may be zero meets another that may be infinite, and
a sum when infinities of both signs cannot meet.
