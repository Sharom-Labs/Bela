# Solveset returns nonfinite points outside its complex domain

SymPy 1.14 can return a finite set containing values that are not in the
requested domain:

```python
x, y = symbols('x y')
solveset(x + y + zoo, x)       # {-y + zoo}
S.Complexes.contains(-y + zoo) # False
```

By definition a solution set over the finite complex plane is a subset of
that plane. Complex infinity, directed infinity and NaN are not its points.
For finite x and y, x+y is finite and adding complex infinity cannot give
zero. Nonfinite parameter specializations make the arithmetic undefined,
not additional zeros. Thus the example has no finite complex solution.
The returned point fails domain membership independently of either solver.
sympy-Bela already returns EmptySet, including seven original legacy inputs with
linear/quadratic formal roots containing infinity or NaN.

The project shrinker takes 60 attempts (description cost 13 to 7) to retain
`solveset(x + 1/0 + y, x)`; the direct spelling above is an additional minimal
regression. All seven complete old/corrected/native outcomes are stable at
hash seeds 0, 1 and 42. An isolated reference audit applies only the existing
native finite-set domain exclusion: remove a candidate when membership is
proved False, never when membership is unknown. All seven whole outcomes
then equal native. This is an algorithmic domain check, not text normalization.

The important controls are preserved: `solveset(x+zoo,x)` already returns
EmptySet in 1.14, ordinary finite roots remain, and `solveset(x+y,x)` still
returns the formal symbolic root -y rather than discarding unknown membership.
`SOLVESET_DOMAIN_CORRECTIONS` pins exact complete wrong/right tuples for only
seven originals and two minimized forms. Unlisted keys and reference drift
are not waived. Inputs and historical outputs remain in
`tests/py/fuzz/solvers/data/solveset_nonfinite_domain.json`, with independent domain
and finite-arithmetic checks in `test_fuzz_backlog_solveset_domain.py`.
No engine fix or copied upstream assertion change is claimed; TEST_EDITS is
unchanged. All 53 focused tests, 6,647 mandatory/related tests and the narrow
2,370-pass solver pre-merge scope (two skips) pass. Seven legacy records are
classified under this verified defect, not claimed as new native fixes.

## Exposed infinite addends before inversion

Two further complete legacy inputs, `1794850614:272` and
`1794860091:241`, expose the same domain defect before inversion. The
first inverts `tanh(x) - c + zoo` into an ImageSet with nonfinite offset;
Native already rejected it. The second solves a rational expression with
an exposed `zoo*y` addend, producing a formal reciprocal coefficient. The
actual 40-attempt shrink (description cost 31 to 13) retains
`zoo*y + 1/x + 27/64`. Both programs formerly returned
`Complement({-64/(zoo*y + 27)}, {0})` for that minimum. At the permitted
specialization `y=0`, this set is `{nan}`, not a subset of Complexes.

For finite x away from poles, an exposed infinite scalar summand cannot
sum to finite zero. A vanishing multiplier makes its product undefined,
not zero; nonfinite cancellations are undefined too. Singular finite
summands do not add zeros. Thus all three full outcomes must be EmptySet.
This is a domain/definedness argument, not a numeric test of infinity.

The engine now rejects these exposed scalar Add/Mul terms before inversion
on subsets of Complexes. It does not descend into powers, functions or
Piecewise branches, and excludes accumulation bounds and noncommutative/
host objects. In particular `1/oo` and `exp(-oo)` still solve as zero, and
the selected finite Piecewise branch survives. Finite symbolic roots retain
unknown membership as before.

An isolated Source `_solveset` audit implements the same independently
justified rule, authenticating the complete guard inputs and restoring the
original function. Exact whole raw/corrected outcomes and the historical
Native sets are pinned in `solveset_nonfinite_addends.json`; only those
three literal pairs are registered under `solveset.nonfinite-addend`.
The wider solver suite also exposes three real-domain products
`x*(x+oo)`, `x*(x-oo)` and `x*(x+zoo)`: Source returns `{0}`, but direct
substitution at zero is NaN. The same scoped rule, with no further algorithm
change, captures the real Dummy's infinite product and gives EmptySet.
These three complete raw/corrected pairs are separately pinned under
`solveset.nonfinite-product` and applied only to the three corresponding
coefficient/source/operation keys. Unlisted coefficients and operations stay
unchanged. No upstream test assertion or TEST_EDITS changes. One legacy finding is a
Native repair and the other a newly classified Source defect. Neither is
claimed as an Arb self-check finding: the scalar checker cannot certify
undefined infinite arithmetic with finite balls.

Round-34 integration also exposed four older inverse-image controls:
`exp(x)+elliptic_k(1)`, `exp(x)+oo`, `exp(x)-oo`, and `exp(x)+zoo`.
At finite complex `x`, `exp(x)` is finite; `elliptic_k(1)` evaluates to
`zoo`. Their exposed infinite addend therefore meets the same definedness
rule above. SymPy 1.14 either raises `KeyError('b_')` while canonicalizing
its invented image or returns an image with an infinite summand; none is
a finite complex zero. The isolated Source rule returns EmptySet at the
complete original equation, before inversion. The exact four raw outcomes,
corrected outcomes, and normalized complex-Dummy guard inputs are pinned
in the data file's `inverses` rows and registered only under the four literal
`solveset.nonfinite-inverse` keys. The controls authenticate those complete
inputs, verify Source restoration, and require exact Native agreement;
there is no broader error normalization or new solver algorithm.

Hunt 4 replayed `solveset(cot(x) - zoo, x)` on pinned SymPy 1.14.0. Its
returned integer image `ImageSet(Lambda(n, n*pi), Integers)` includes
`x=0`, a pole of `cot`, not a zero of the equation. At every finite complex
point where cotangent is defined it is finite, so subtracting `zoo` cannot
produce zero. Both Bela interfaces returned the exact empty set.

Five seed-877 replays (record `:1562`, its power mutation, and the
linked addend fixtures) also certify the actual `Complement` output:
setting the unconstrained multiplier `y=0` makes `zoo*y` undefined and
the returned singleton reciprocal candidate `nan`. Excluding zero does
not remove `nan`. Both Bela interfaces returned the empty set.

The seed-887 argument-scale mutations reproduce the defect with
`sin(2*x) - oo`, `cos(2*x) - zoo`, and `cot(2*x) - zoo`. The first
returns nonfinite image-set members (evaluate the index at zero),
the second returns `{nan}`, and the third includes `x=0`, a pole and
not a root. Both Bela interfaces return `EmptySet` for these three
inputs.
