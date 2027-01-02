# Boolean equivalence simplification deletes positive infinity

SymPy 1.14 returns a Boolean with a different truth value at an explicitly
admitted point:

```python
y = Symbol('y', extended_real=True)
e = Equivalent(y > 0, Rational(2, 3) < y)
e.subs(y, oo)                 # True
simplify(e).subs(y, oo)       # False, wrong
```

By the truth table of equivalence, both predicates being True gives True.
On the extended real line the exact expression is `y <= 0 or y > 2/3`:
both predicates are False when y<=0, differ when 0<y<=2/3, and are both
True when y>2/3, **including positive infinity**. Negative infinity is
also a True control. The reference adds `y < oo` to the upper interval,
incorrectly deleting that endpoint. This is not a branch, argument-order
or default-symbol-domain convention: `extended_real=True` explicitly admits
both infinities, and the original expression is defined there.

Native already preserves that point. The original legacy case
`1794824369:221` has `Equivalent(6 > -2.5*y, Xor(x,x,2/3 < y))` with a
20-bit Float. Actual differential shrinking takes **80 attempts**,
description cost **17 to 12**, retaining
`Equivalent(0 > -y, 2/3 < y)`. The shrink has only exact integer/rational
coefficients, independently isolating the Boolean-domain defect from Float
rounding. Both original and actual shrink are True before substitution-based
simplification at positive infinity, whereas their reference simplified
results are False and native's remain True. All six complete old/native
outcomes are stable in fresh workers at seeds 0/1/42. An earlier cold-run
timeout is retained as uncredited evidence, not changed to a successful value;
the final confirmation uses the same five-second budgets.

`BOOLEAN_INFINITY_CORRECTIONS` pins exactly two literal whole wrong/right
outcomes. Unknown keys pass through and reference drift fails closed.
`tests/py/logic/test_fuzz_backlog_boolean_infinity.py` checks the independent
truth table, both infinite endpoints, exact finite endpoints, an explicitly
extended-real symbol, finite-real controls and correction scope. Full original,
actual shrink and before/after data are retained in the adjacent JSON fixture.
No engine fix, broad Boolean-output waiver, copied upstream assertion change
or TEST_EDITS edit is claimed; one legacy record is classified under this
independently verified reference defect.


### Related finite-boundary failure

The same historical input has a distinct failure at a finite point.
`Float('-2.5', 5)` stores exactly `-5/2`, so `6 > -2.5*y` is equivalent
to `y > -12/5`. The pinned simplifier instead uses the stored 20-bit
boundary `-629146/262144`. At `y = -2400001/1000000`, strictly between
those cuts, both original predicates are false and their equivalence is
true. The simplified reference answer is false. This also reproduces
with `Float('-2.400001', 60)` as the substitution and with the upper
cut `1/3` instead of `2/3`.

The earlier archived native outcome shared the finite-boundary defect.
Hunt 4 now preserves the exact cut before building the Boolean cells
and checks both interfaces against the same independent truth table.
The frozen historical correction entry remains unchanged.

### Dropped equality with an infinite product

SymPy 1.14.0 also drops the right-hand Boolean operand in this example
(historical record `:1436`, seed 883):

```python
from sympy import And, Eq, Equivalent, Ne, Rational, S, log, oo, pi, simplify, sqrt, symbols

x, y, z = symbols('x y z')
left = Rational(3, 4)*x > log(4)
right = And(y, Eq(x + z - 2, oo*y, evaluate=False),
            Ne(sqrt(3)/2, pi*x**2, evaluate=False))
f = Equivalent(left, right, evaluate=False)
point = {x: 1, y: 1, z: oo}
assert f.xreplace(point) is S.false
assert simplify(f).xreplace(point) is S.true
```

At the witness the left predicate is false, but all the right-hand
conjuncts are true. The simplification incorrectly acts as if the
right operand is always false. Both sympy-Bela interfaces preserve the
operand in disjunctive normal form. Changing `log(4)` to `log(3)`
keeps the same counterexample. The full input is seeded in
`tests/py/fuzz/document_seeds/simplify-equivalence-unbounded-operand.json`.

The seed-883 document replay also preserves this witness when the left
side of the inner equality is shifted by another finite integer, or
when the last guard uses `pi/x` instead of `pi*x**2`. At `x=y=1, z=oo`
both guards involving the power of `x` give the same defined truth
value. SymPy still loses the unbounded operand; both Bela interfaces
keep it in the Boolean expansion.
