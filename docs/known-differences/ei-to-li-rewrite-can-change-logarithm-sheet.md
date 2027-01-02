# Ei-to-li rewrite can change the logarithm sheet

Pinned SymPy 1.14.0 rewrites an unrestricted `Ei(z)` as `li(exp(z))`.
The principal logarithm in `li(w) = Ei(log(w))` does not invert `exp`
outside the principal strip. For `z = 1 + 7*I`, `log(exp(z))` is
`1 + (7-2*pi)*I`, not `z`.

```python
import sympy as s
from flint import acb, ctx

assert s.__version__ == '1.14.0'
z = s.Symbol('z')
assert s.Ei(z).rewrite(s.li) == s.li(s.exp(z))
with ctx.workprec(160):
    v = acb(1, 7)
    assert not v.ei().overlaps(v.exp().log().ei())
```

sympy-Bela keeps the original `Ei` outside the open strip `abs(im(z)) < pi`,
including at ambiguous endpoints; it still uses `li(exp(z))` inside.
The direct rewrite of `Ei(log(w))` to `li(w)` is unchanged.
