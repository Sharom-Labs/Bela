# Simplifying an inequality can introduce an indeterminate sum

Pinned SymPy 1.14.0 moves terms across an inequality containing infinity:

```python
from sympy import Le, oo, symbols

x, y = symbols('x y')
f = Le(x - oo, -25.0*y)
point = {x: -oo, y: oo}
assert f.xreplace(point) == True
f.simplify().xreplace(point)  # TypeError: Invalid NaN comparison
```

The input evaluates to `-oo <= -oo`, which is true. The simplified
form is `1.0*x + 25.0*y <= oo` and its left side at the same point is
`-oo + oo`, which is undefined. Both sympy-Bela interfaces instead reverse
both sides and the order together, preserving the domain of definition.

This is historical record `:361` (seed 877); the coefficient-20
variant fails at the same point. Replay seed:
`tests/py/fuzz/simplify_infinite_affine_terms.json`.

In `simplify_logic` record `:1101` and its threshold mutation, the
same rewrite occurs within the live branch of an `ITE`:

```python
from sympy import Le, S, Symbol, oo, symbols

x, y = symbols('x y')
k = Symbol('k', integer=True)
f = Le(y + oo, 2*x + k)
point = {x: oo, y: oo, k: S.Zero}
assert f.xreplace(point) is S.true
f.simplify().xreplace(point)  # TypeError: Invalid NaN comparison
```

In the full seed the guard selects the XOR branch at `k=0`; with
`x=y=oo, n=-1, o=1`, its inputs are true and false. Moving `y` across
the second comparison introduces the undefined `oo-oo`. Both Bela
interfaces preserve the ordered comparisons. Full replay seed:
`tests/py/fuzz/document_seeds/nested-ite-ordered-infinity.json`.
