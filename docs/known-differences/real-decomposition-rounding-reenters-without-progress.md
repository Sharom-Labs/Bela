# Real-decomposition rounding reenters without progress

SymPy 1.14 raises RecursionError while simplifying a defined Bessel Y
expression whose numeric order is `sqrt(2-exp(I)-exp(-I))`. Both libraries'
original constructors are identical. sympy-Bela preserves that expression.

## Exact failing algorithm step

`BesselBase._eval_simplify` calls `besselsimp`, whose half-integer-order test
computes `order % 1`. `Mod.eval` tries `int(order)`, which calls
`Expr.round`. The order is numeric but its cached extended-real fact is
unknown. Its exact real/imaginary decomposition is `(order, 0)`. The source
round algorithm tests that the imaginary component equals zero and returns
`r.round(n)` — **the identical receiver and identical argument**. No measure
decreases: this call repeats until Python raises RecursionError.

Independently, the order is `|1-exp(i)| = 2*sin(1/2)`, which is positive and
real. Rigorous 384-bit Arb intervals put it between 0.95 and 0.96. Its
integer part is zero; it is not a half integer, so the Bessel expansion must
not apply. This also shows there is no domain error justifying recursion.

## Scoped algorithm correction

When the imaginary component is proven zero and the decomposition returns
the identical real receiver, wrap it in an **unevaluated real projection**
before recursing. `Re(x)=x` when `Im(x)=0`; the wrapper supplies the real
metadata and ensures numeric evaluation uses the real component. The rest
of the authentic round algorithm is unchanged. Simply skipping the recursive
branch is insufficient: later code can try converting an approximate
complex value with a tiny imaginary residual to Integer.

The scoped test reference pins the inspected source step, changes only this
no-progress branch, and restores the original method. It does not replace a
Bessel input, rewrite an actual native answer, catch arbitrary errors, or
use a literal answer lookup. Whole original and actual 40-attempt-minimum
inputs are retained, with strict literal old/corrected outcome pairs in
`tests/py/fuzz/functions/data/bessel_round_real_projection.json`. Native results
are literally their original constructors, not numeric replacements.
Ordinary real and complex rounding controls remain unchanged.

Legacy record `1794823660:26`: source nontermination, not an Arb-proved
wrong scalar answer or new self-check finding. About 20 finite Arb points
provide native-value sanity checks; singular/unsupported points are skipped.
Exact unchanged constructors provide the primary value-preservation proof.
No blanket exception waiver, upstream assertion or TEST_EDITS is changed.
