# `apart` distribution loses a defined signed infinity

```python
from sympy import Symbol, apart, nan, oo

x = Symbol('x')
f = (x + 2)*(x + oo)
g = apart(f, x)  # x**2 + oo*x + oo on SymPy 1.14.0
assert f.subs(x, -1) == oo
assert g.subs(x, -1) is nan
```

At `x = -1`, the factored input is `1 * (+∞) = +∞`. Distributing the
product manufactures the indeterminate sum `-∞ + ∞`. There is no
denominator to decompose, so the factored input should be preserved.

In historical case `1794843287:57`, specialize the input at `p = 2`,
`k = -2`, `x = 1`, `y = pi/2`. The finite factors are both one, but
the expanded output contains opposing infinities. Seed 877 refuted
pinned SymPy 1.14.0 and both pre-fix sympy-Bela interfaces with that witness.
Lane C commit `bde54c8fd` extended the existing protection to products
with multiple free symbols. The exact-output guard in
`tests/py/fuzz/polys/test_fuzz_backlog_inexact_factor_adoptions.py` retains
the pinned SymPy bytes but requires the entire factored result from Bela.
This is a documented dialect correction, not an inexact-domain exception:
restoring the reference's inexact-domain conversion still yields the wrong
expansion.

The minimized replay descriptor is `tests/py/polys/data/apart_signed_infinity_hunt4.json`.

The seed-883 literal-free mutation changes the first factor's `x` term to
`3*x`. At the same assignment that factor is three rather than one;
the input still equals positive infinity, while the reference output
still sums opposing infinities. Both Bela interfaces retain the factored
value.

The seed-877 mutation that instead scales the first factor's `k` term
by three has a witness at `p=8, k=-2, x=1, y=pi/2`. Its factored value
is still positive infinity, while the reference expansion is indeterminate.

The signed case also reproduces for both decomposition algorithms:

```python
from sympy import Symbol, apart, nan, oo
x = Symbol('x', real=True)
for sign in (-1, 1):
    expr = (x + 2)*(x + sign*oo)
    assert expr.subs(x, -1) == sign*oo
    for full in (False, True):
        assert apart(expr, x, full=full).subs(x, -1) is nan
```

The same distribution error occurs when infinity is a separate factor:
`apart(5*(y - Float('2.5', 5))*(-oo/3), x)` returns an expansion that
substitutes to `nan` at `y=1`. The factored value is `+oo`. The replay
mutation with scale `6` has the same witness. Here `x` is the explicitly
selected generator and does not occur in the input.
