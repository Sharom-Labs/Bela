# Piecewise affine equality loses its branch at infinity

Pinned SymPy 1.14.0 folds the equality for a symbol with no finiteness
assumption:

```python
import sympy as sp
x = sp.Symbol('x')
f = sp.Piecewise((1, sp.Eq(x, x - 1)), (0, True))
print(f.subs(x, sp.oo))  # 0, expected 1
```

For every finite `x`, `x != x - 1`. At `oo`, subtracting a finite constant
leaves `oo`, so the first branch is selected. This can also be checked by
substituting into the held equality `Eq(x, x - 1, evaluate=False)` before
constructing the `Piecewise`. Cancelling the common `x` is valid only with
finiteness established. sympy-Bela retains the branch for an unrestricted symbol
and still simplifies the equality for a symbol declared finite.

Hunt 4 found this shape in historical `assumptions` differences. The
counterexample concerns the value after substitution, not the rendering or
whether a conservative structural predicate such as `is_polynomial` can
classify the unspecialized expression.

The exact replay descriptor is `tests/py/core/expr/equality/data/piecewise_affine_endpoint.json`.

The same premature fold changes a Boolean value independently of
`Piecewise`. Pinned SymPy 1.14.0 returns `True` for `to_cnf(Ne(x, x + 1))`.
At `x = oo` the held inequality compares `oo` with itself and is false.
Likewise, for `p` positive and `z` an unrestricted Boolean atom,
`to_cnf(And(Eq(x, x + p), Not(z)))` returns `False`; at `x = oo`,
`p = 1`, and `z = False`, both operands are true. In each example the
relation is lost during construction, before `to_cnf` runs.

The fold also changes `to_cnf(Not(Xor(Lt(9/2, z/r), Eq(x + 5/6, x))))`
when the fractions are exact and `r` is real. At `x = z = oo` and `r = 1`,
both inner relations are true, so the negated XOR is true. The returned
`Ge(9/2, z/r)` is false. Replacing `5/6` with `1/2` gives the same witness.

The seed-883 `args` replay also isolates the constructor error without
`Piecewise`: `Eq(x + 2, x)` is already `False` in pinned SymPy 1.14.0.
But with `x=oo` both original operands are `oo`, so the equality is true.
The historical large-integer and floating-offset forms have the same
witness. Negating `Ne(x + c, x)` produces the same issue for finite `c`.
Both Bela interfaces retain the original equality in all seven replays.

Four seed-883 `free_symbols` replays expose the same constructor loss.
With `p` positive, `Eq(p + y, y - 2)` and its zero-offset variant are
true at `p=1, y=oo`, but pinned SymPy folds them to `False`. Likewise,
`Eq(y, E + y)` is true at `y=oo`; wrapping it in `Xor` with either
`(-oo)**3 >= p` or `(-oo)**4 >= p` flips the returned truth value at
that point. The empty symbol sets describe the already-folded Boolean
constants; the fault is in construction, not symbol collection.

Nested Boolean constructors can hide the same loss. In history record
`:1189`, `x=oo, k=0, o=1, z=False` makes every conjunct true, including
`Eq(x, x + 3/4)`, but pinned SymPy produces `False`. In record `:1668`,
`z=False, y=13, p=1, x=oo` selects the implication with true antecedent
and false consequent `Ne(x ± 1, x)`. Pinned SymPy produces `True` for
both offsets. Both Bela interfaces retain the original comparisons.

The seed-883 constructor probes also show the effect on parity. In
`:214`, take `x=oo, y=1, q=0`: the affine `Ne` compares `-oo` to `-oo`
and is false. Removing it changes the enclosing `Xor` from true to false.
In `:1817`, take `x=oo, y=False, z=True`: both comparisons in the `Xor`
are false, but the reference folds the affine `Ne` to true and reverses
the result. Both literal mutations retain these exact witnesses, and
both Bela interfaces preserve the comparisons.

Two more enclosing equivalences preserve the witness. In record `:690`,
`x=1, y=oo, z=-1, p=1` makes all three operands of `Equivalent` true,
including `Eq(y+2,y)`. The other disjunct is false. In `:954`, take
`x=oo, y=1, p=1, r=0`: both operands of `Equivalent` are false,
so its conjunction with `Eq(x,x-c)` is true for either recorded offset
`c`. Pinned SymPy returns false at both witnesses and their mutations;
both Bela interfaces retain the comparisons.

In seed-883 record `:378`, use `x=oo, m=0, p=1, z=True, y=1, k=0`.
The antecedent selects `z`, and the consequent's `Ne(x, x+2)` guard
is false, so the implication is false. The reference discards the guard
and selects `Ne(besselj(6,0), y**n)`, which is true for both `n=-1` and
`n=0`. Both Bela interfaces preserve the guard and its free symbol `x`.

The `free_symbols` probe for record `:465` sees `False` after SymPy
constructs `Eq(y-I,y)`. At `y=zoo`, adding the finite shift leaves
complex infinity unchanged, so the held equality is true. In `:1476`,
first set `k=0`, then take `x=True, y=oo, o=1`. The affine equality
`Eq(y-o,y)` is true. Its omission flips the enclosing parity from false
to true for both recorded powers of `o`. Bela preserves the comparisons.

In history record `:979` and its literal mutation, the `ITE` guard
is `Ne(x + d, x + E) | (GoldenRatio*z > 3*x/4)`, with `d` stored as
`4.0` or `5.0`. At `x=oo, z=0` both disjuncts are false, so the
fallback `cos(k) >= y/3` is selected. With `y=0`, it is true at `k=0`
and false at `k=2` (since `pi/2 < 2 < pi`). SymPy 1.14.0 instead
selects the other branch before substitution. That branch has no `k`
and cannot reproduce both values. Both Bela interfaces preserve the
guard and the fallback. This is a construction error observed through
`free_symbols`, not an error in traversing the already simplified tree.

The assumptions replays expose the same constructor defect. In record
`:765`, `Eq(x-1/2, x)` is true at `x=oo`. The `Piecewise` therefore
contributes `z`, not `20000000000`. At `z=0, k=0, c=1, y=1`, the
common `bessely(k,c)/y` term is finite, so the collapsed expression
differs by exactly `20000000000`. Its positive polynomial verdict
is about the collapsed tree, not the original conditional.

In record `:1321` and its offset mutation, `Ne(x+n, x+1)` is false
at `x=oo` for both `n=4` and `n=5`. With `z=1`, the original fallback
is finite (`Float('0.1') + 7/3`). SymPy constructs `zoo` and reports
`is_infinite=True` instead. Both Bela interfaces preserve the condition
and abstain on unconditional finiteness.
