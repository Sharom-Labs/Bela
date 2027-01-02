# Simplifying a nonfinite equality discards a Piecewise branch

Pinned SymPy 1.14.0 simplifies `Eq(x/0, x + o)` to false even though the
symbol `x` has no finiteness assumption. For example:

```python
from sympy import Eq, Symbol, zoo

x, o = Symbol('x'), Symbol('o', odd=True)
f = Eq(x/0, x + o)
point = {x: zoo, o: 1}
assert f.subs(point, simultaneous=True) == True
assert f.simplify().subs(point, simultaneous=True) == False
```

At the given point, both sides are complex infinity: `zoo*zoo` and
`zoo+1` both evaluate to `zoo`. Cancellation using field rules does
not preserve this equality.

The historical composition uses `Eq(k/0, o + x)` as the first guard of
a Piecewise exponent, with `k` integer. The exponent in that branch is
the fractional part of an integer, i.e. zero. At `x=zoo, k=o=w=1`, the
first branch is taken and the positive integer base raised to zero is 1.
The simplified output drops the branch, so its exponent is complex
infinity and it returns `nan` instead. Both sympy-Bela interfaces retain the
branch. The two raw seeds and regression observations are recorded in
`tests/py/fuzz/core/data/relational_nonfinite_composed.json`.

A separate Boolean entry point, `Not(Ne(zoo*x, pi - y)).simplify()`,
also returns false in SymPy. At `x=1, y=zoo`, `pi-y` and `zoo*x` are
both `zoo`, so the negated unequality must be true. Both Bela interfaces
preserve the equality. Raw replay: `tests/py/fuzz/simplify_negated_ne_zoo.json`.

Eager equality cancellation also affects `subs` when the substitution
target is absent. In seed-877 record `:327`, `Eq(x + pi, x + n)` is
false at finite values for negative `n`, but true at `x=oo, n=-1`.
With `y=True` and `p=1`, the surrounding Boolean expression is true
there; pinned SymPy returns false. In record `:789`, the relevant
branch is `Eq(x, x + 1/2)`. At `x=oo` and `z=False` that branch
must return true; SymPy discards it and returns `z`. Both Bela
interfaces preserved both equalities, including their historical mutants.

The seed-877 `simplify_logic` replay `:932` returns false for
`Eq(a*x*zoo, z+z)` at `a=10` and at the mutant `a=8`. With `x=1`
and `z=zoo` both sides are `zoo`, so the predicate is true.
Both Bela interfaces retain the equality.

The same issue occurs before real/imaginary decomposition in the
historical `as_real_imag` replay (`findings-500aa6a54.jsonl:1226`, seed
883). A smaller reproducer in SymPy 1.14.0 is:

```python
from sympy import Eq, Piecewise, S, Symbol, oo

x = Symbol('x')
k = Symbol('k', integer=True)
f = Piecewise((3, Eq(x, x + k - S.Half)), (0, True))
assert f.as_real_imag() == (0, 0)
assert Eq(oo, oo + 0 - S.Half) is S.true
```

At `x=oo, k=0` the intended branch is 3, not 0. In the full expression,
choose also `y=2, q=1, c=0`. The real coordinate is too small by 12 in
the original and by 4 in the branch-literal mutation. Both Bela
interfaces retain the branch and pass the exact decomposition check.


Replacing `Ne(x, 1)` with `(x < 1) | (x > 1)` in a Piecewise is also
invalid for an unrestricted `x`. At `x = I` the unequality is true,
while neither ordering is defined. Bela keeps the unequality.

An oscillatory infinity can give a whole accumulation interval, not a
real point. For instance `cos(-oo)` accumulates throughout `[-1,1]`.
Comparing that object with `beta(2,o)` for symbolic odd `o` (which can
include the pole `o = -1`) is not an ordinary real inequality. Bela
keeps the Piecewise guard unresolved and declines its real inequality
solver, where SymPy recurses.
