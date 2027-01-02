# Finite complement loses a symbolic exclusion

Pinned SymPy 1.14.0 simplifies `Complement(FiniteSet(z, 3, 6),
FiniteSet(6))` for a real symbol `z` to `{3, z}`. Substituting `z=6`
then gives `{3, 6}`. Run the witness in
[`pinned.py`](../../just/fuzzing/recurrence_pde_sets_hunt/pinned.py).

By definition, `6` cannot be a member of a set difference with `{6}` on
the right: `{6, 3, 6} - {6}` is `{3}`. For `z=7` the result is `{3, 7}`.
Dropping `6` from the left is safe only if the exclusion survives for
all remaining elements of unknown equality. sympy-Bela keeps the difference
unevaluated in this case, so substitution gives the correct result.

Two parity fixtures exhibit the same issue. For `{1, 2, x} - {2, y}`,
setting `x=2, y=3` gives `{1}`, not `{1, 2}`. For `{x, y} - {x}`,
setting `x=y=2` gives the empty set, not `{2}`.

The upstream guards also cover string inputs (which sympify to symbols),
integer symbols in Wester B3, and `{1, 2, x} - {x, y, 2, 3}` in
`test_issue_9808`. In the last case, `x=1, y=4` gives the empty set;
dropping the exclusion of `x` would incorrectly retain `1`. The adopted
assertions check these substitutions without requiring a particular
unevaluated representation.

The seed-877 replay found another instance in a nested symmetric
difference and its literal mutation. The minimized witness is
`tests/py/sets/data/complement_symbolic_alias_hunt4.json`: SymPy 1.14.0
returns `{1}` from `Complement(FiniteSet(1, y), FiniteSet(y))` for an
unrestricted `y`. At `y=1` the difference is empty; at `y=I` it is `{1}`.
Subtracting a member already present in the minuend cannot remove its
exclusion from the other candidates' membership tests.
