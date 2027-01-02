# Factorial gamma ratios discard infinite polynomial specializations

SymPy 1.14 simplifies
`ff(zoo*(n + S.Half), 1 + sqrt(p))`, with negative n and positive p,
to 1. sympy-Bela formerly simplified it to NaN. **Neither answer is correct**
throughout the expression's supported parameter specializations.

## Independent definition and witness

For positive integer m, falling and rising factorials are monic polynomials
of degree m, respectively the products of `z-j` and `z+j` for `0<=j<m`.
If `|z|>2m`, every factor has absolute value at least `|z|/2`. Their absolute
values therefore tend to infinity as `|z|` tends to infinity: each polynomial
has a pole at the point at infinity of the Riemann sphere. Its extended
value there is complex infinity, not 1 or NaN.

In the original expression choose n=-2 and p=1,4,9. The base is complex
infinity and the orders are 2,3,4. Both libraries' original constructors
correctly specialize to zoo, while their simplified expressions specialize
to 1 and NaN. These are valid negative/positive parameter values, not an
invalid real-branch substitution. The actual 40-attempt fuzzer shrink changes
the coefficient to n+1 and reduces descriptor cost 20 to 19; the same n=-2
witness works there too.

The gamma quotient identity cannot be evaluated at infinity by cancelling
its undefined gamma factors. Direct gamma rewrites also lose these
specializations. A gamma-rewrite-only guard is insufficient: combinatorial
normalization can expand the remaining nonfinite arithmetic using finite-field
rules and still turn the held function into NaN.

## Correction and limits

Bela preserves the existing rising/falling factorial when a gamma rewrite
encounters explicit scalar nonfinite base arithmetic. Gamma and
combinatorial normalization likewise avoid finite-field transformations
across such factorials, including nested occurrences. The shared predicate
walks scalar Add/Mul/Pow arithmetic; it does not mistake interval endpoints
or arguments of opaque functions for a scalar nonfinite value. Finite gamma
identities and existing constructor evaluation remain unchanged.

A scoped source reference applies these same domain preconditions, not an
output substitution. Literal original/minimum old and corrected outcomes
are pinned in `tests/py/fuzz/functions/data/factorial_nonfinite_gamma.json`.
Tests cover both factorial shapes, gamma rewrites and normalizers, finite
controls, exact polynomial degrees/leading coefficients and the valid
specializations above. The native correction is in engine kernels, not
Python argument handling or native-object adapters.

Legacy record: `1794860461:131`. This is an existing differential finding
certified from definitions and the supported meromorphic extension, **not**
a new finite-point Arb self-check finding. The numeric referee correctly
reports unknown on these literal-infinity inputs. No Arb ball at infinity
or general correctness of every nonfinite factorial convention is claimed;
in particular the separate real-infinity/negative-order constructor behavior
is outside this correction. Fixed infinite orders on a generic base are also
outside this guard: they have no integer-order specialization, and their
existing normalizer/invalid-comparison protocol is unchanged. No upstream
assertion or TEST_EDITS is changed.

The same issue occurs for reciprocal order `1 + 1/sqrt(p)` (historical
record `:1569`). With `n=-2, p=1, y=1`, the unsimplified historical
inputs `digamma(0)*(n + 1/2)` and `y/y + 1/sqrt(p)` give `zoo` and 2
respectively. Pinned SymPy returns 1 after simplification; both Bela
interfaces retain the factorial. The raw seed is
`tests/py/fuzz/factorial_reciprocal_order.json`.


## A beta function at a numerator pole is not necessarily finite

For a fixed positive integer `m`, the gamma recurrence gives
`beta(m, z) = (m−1)! / [z(z+1)…(z+m−1)]`. The poles at `z = 0, −1,
…, 1−m` are genuine; the gamma poles at integers `z ≤ −m` cancel in
this one-variable continuation. In particular `beta(5, -3)` has a pole,
whereas `beta(5, -5)` tends to `−1/5`. SymPy's assertion that the first
is real is not justified. Bela keeps the pole held without claiming
reality and proves reality for the cancelled case.

When both beta arguments are negative integers, the singularity is
not removable. For instance `beta(-1+t,-1+t)` grows as `4/t` as
`t → 0`, but with opposite offsets its denominator has a pole while
the numerator is finite for nonzero `t`. Neither this beta value nor a
real offset or square of it can be inferred to be finite and real.
