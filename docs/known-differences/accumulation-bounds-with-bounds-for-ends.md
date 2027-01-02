# Adding a multiple of accumulation bounds puts bounds inside bounds

Pinned SymPy 1.14.0 takes `r*AccumBounds(0, 1)` for one real number and shifts
the other bounds by it, so the ends of the result are sets, not numbers:

```python
from sympy import AccumBounds, S, Symbol, oo

r = Symbol("r", real=True)
total = AccumBounds(0, 1) + r * AccumBounds(0, 1)
nested = AccumBounds(AccumBounds(-1, 0), AccumBounds(0, 1))
assert total.subs(r, -1) == nested
try:
    S.One in nested
except TypeError:
    pass
else:
    raise AssertionError

unbounded = AccumBounds(0, oo) + r * AccumBounds(0, oo)
assert unbounded == AccumBounds(r * AccumBounds(0, oo), oo)
```

For `r = -1` the sum of the two sets is `AccumBounds(-1, 1)`, which has 1. `Add` of the same
two terms keeps them as a sum, which is right.

sympy-Bela keeps the sum when the product isn't known to be real. That covers
unbounded bounds times a factor that may be zero (`0*oo` is `nan`, see
[products that can be `nan`](extended-real-products-and-sums-can-be-nan.md)).
With finite bounds and a real factor it shifts the other bounds as SymPy does, and
gives `AccumBounds(-1, 1)` as soon as `r` is `-1`: bounds for ends are replaced by
their lowest and highest end.


## Bounds that contain values the function doesn't reach

`limit(sin(x) - sin(x + 1), x, oo)` is `AccumBounds(-2, 2)` in SymPy, from the
bounds of each term. The difference is `-2*sin(1/2)*cos(x + 1/2)`, so it stays
between `-2*sin(1/2)` and `2*sin(1/2)`, about 0.9589 in size. The answer here has
these bounds.
