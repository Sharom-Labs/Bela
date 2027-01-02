# Unequality cancels a finite offset at complex infinity

Pinned SymPy 1.14.0 eagerly reduces `Ne(y, y + I)` to true for an
unconstrained symbol. At `y = zoo`, adding `I` leaves complex infinity
unchanged, so the unequality is false:

```python
from sympy import I, Ne, Symbol, false, true, zoo

y = Symbol('y')
assert Ne(y, y + I) == true
assert Ne(y, y + I, evaluate=False).subs(y, zoo) == false
```

The historical `collect` replay `:1199` puts this comparison in a
Piecewise whose first value is `k*r` and whose fallback is `exp(2)`.
It raises that Piecewise to power `-2` (mutant: `-4`) and multiplies
by `cos(y**n)`. At `y=zoo, k=r=1, n=-1`, the cosine is 1 and the
fallback contributes `exp(-4)` (mutant: `exp(-8)`). The eager comparison
discards the fallback and the upstream result instead gives 1.

Both sympy-Bela interfaces preserve the comparison and the fallback. The raw
seed is `tests/py/fuzz/collect_complex_infinity_piecewise.json`.

The same cancellation also fails at *signed* infinity. In the seed-877
`expand` replay `:965`, `Piecewise((w*x, Ne(1-x, -x)), (E, True))`
should return `E` at `x=oo, w=1`: both comparison operands are `-oo`.
Pinned SymPy drops the fallback and returns `oo`. The offset-2 mutant
behaves the same way. Replay seed:
`tests/py/fuzz/expand_infinite_piecewise_fallback.json`.

Record `:1346` subtracts `Piecewise((x - N, Ne(z, z + 100)),
(j*c*k, True))` from `tan(-2)`, for `N = 18446744073709551617`.
At `z=oo, x=0, c=k=1`, the correct value is `-tan(2) - j`; SymPy
returns `-tan(2) + N` for both `j=2` and `j=4`. Both Bela interfaces
keep the fallback in all four replays.

The seed-877 `subs` record `:993` loses a nested fallback in the same
way. The substitution is `y -> y*x`; it does not change the inner
comparison `Ne(x + Float('2.0e+10'), x + GoldenRatio)`. At `e=20`,
the outer comparison selects the nested Piecewise, because
`12 - (1/2 + 20) < -2 < sec(1) + csc(5)`. At `x=oo`, the two shifted
values are equal, so the inner fallback returns `zoo`. Pinned SymPy
returns `sqrt(I)` instead. Both Bela interfaces preserve the fallback,
including the mutant that rescales `zoo` by another nonzero rational.

A related failure in `simplify` record `:1573` collects opposite slopes
onto one side of an unequality:

```python
from sympy import Ne, S, Symbol, simplify, zoo

y = Symbol('y')
w = Symbol('w', nonzero=True)
f = Ne(w + y, -y/2)
point = {w: S.One, y: zoo}
assert f.xreplace(point) is S.false
assert simplify(f).xreplace(point) is S.false  # fails: returns true
```

The original sides both become `zoo`. Simplifying to `Ne(2*w, -3*y)`
leaves one side finite and changes the result. In the enclosing Boolean
formula, `x=I, y=zoo, z=true, w=1` changes true to false on all three
pre-fix backends.

Replay seed: `tests/py/fuzz/document_seeds/zoo-opposite-slopes.json`.

The literal mutation `Ne(w+y,-y)` fails at the same point: the
collected form is `Ne(w,-2*y)`.

In `subs` replay `:1572` the same cancellation loses the consequent of
an implication at signed infinity:

```python
from sympy import ITE, Implies, Ne, Rational, Symbol, false, oo

x, z = Symbol('x'), Symbol('z')
point = {x: oo, z: false}
held = ITE(~z, Implies(x, Ne(x + 10, x + Rational(1, 3), evaluate=False)), false)
assert held.xreplace(point) is false
collapsed = ITE(~z, Implies(x, Ne(x + 10, x + Rational(1, 3))), false)
assert collapsed.xreplace(point) is not false
```

Both operands of `Ne` become `oo`. The antecedent `oo` is accepted as
true by `Implies`, so the selected branch is false, not true. The original
and its literal mutation preserve this guard on both Bela interfaces.
Replay seed: `tests/py/fuzz/document_seeds/subs-infinite-implication.json`.

The seed-883 document mutation uses `Ne(w + y, -y/3)`. The same
`w=1, y=zoo` witness refutes the collected `Ne(3*w, -4*y)`, which
compares a finite value with `zoo`. Both Bela interfaces return
`Ne(y/3, -w-y)`, which preserves the original comparison.
