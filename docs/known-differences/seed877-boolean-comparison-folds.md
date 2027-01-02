# Seed 877: Boolean transformations discard attainable equalities

Pinned SymPy **1.14.0**. The inputs below include integer-literal
mutations. These are exact Boolean counterexamples, not formatting
discrepancies.

## Affine equality at signed infinity

For any nonzero finite real `a`, `Eq(x+a,x)` is false on the finite real
line and for finite complex `x`, but true at both signed infinities.
The reduced reproducers below have no undefined arithmetic at their
witnesses. Evaluate the raw comparisons after substituting the given
numbers, not an already-folded `Eq` or `Ne`.

| Rows | Raw Boolean and assignment | Exact result | SymPy `to_cnf` |
| --- | --- | --- | --- |
| 16, 17 | `Implies(Ne(x**(-d), x), Equivalent(False, Eq(x+1,x)))`, `d=1,3`, `x=+oo` or `-oo` | `False`: `Ne(0,x)` and the translated equality are both true | `True` |
| 24, 25 | `Equivalent(False, Ne(x,x+7/3))`, `x=+oo` | `True`: both inputs are false | `False` in the original ITE form |
| 28, 29 | `Not(Xor(9/2<z, Eq(x+a,x)))`, `a=5/6,1/2`, `z=x=+oo` | `True`: both predicates are true | `False` |
| 34, 35 | `Equivalent(ITE(Eq(x+2,x), x<0, -3.14159<=x+1), False)`, `x=-oo` | `False`: the ITE selects `x<0`, which is true | `True` |

sympy-Bela already retains these comparisons in both interfaces; the new
regressions exercise the original forms with the same witnesses. This is
the same premature cancellation defect as the [Piecewise example](piecewise-affine-equality-loses-infinity-branch.md).

## Complex infinity under `simplify_logic`

```python
import sympy as s
x, z = s.symbols('x z')
expr = s.Eq(10*s.zoo*x, 2*z)
print(s.simplify_logic(expr))                      # False
print(expr.subs({x: 1, z: s.zoo}, simultaneous=True))  # True
```

The mutation replaces 10 with 8. The two products at `(1,zoo)` are
exactly `zoo`, and `Eq(zoo,zoo)` is true; at `(1,0)` the equality is
false. A finite nonzero scalar times `zoo` is `zoo`, while zero times
`zoo` is `nan`, and neither directed real infinity equals `zoo`.
The constant `False` therefore loses a defined input. Bela retains the
symbolic equality, but its old comparison of `zoo` to a partially
substituted `2*z` could also fold prematurely. The engine fix preserves
that comparison until the other operand's domain is known, including
when substitutions are applied one at a time.
