# Corrections 1226 handoff

Branch `corrections-1226`, based on reviewed commit `12fa4c9e`.

## Part 1 — complete

`19f4373b` resolves the six standalone Rust failures: install the numeric
provider in the harness, test the value instead of display order or a
particular closed form, and stop asserting internal work scheduling.
`86314242` fixes or reconciles the 36 Bela Python entries: CPython 3.15
star-call, slice, weak-reference, and string-format diagnostics, plus
mapping-unpack exception propagation. Eight scoped Python files passed
(1,293 tests) and the standalone `bela-simplify` run passed (65 tests).
The two separate reference-only compiler guards were not changed. A broader
scoped Rust protocol check timed out while compiling; no pass is claimed.

## Part 2 — paused

Started with local umbrella `31017.md`. Ran 62 distinct reproductions
(including variations), each in a Bela subprocess capped at 10 seconds.
This is an initial observation pass, not a completed independent audit of
that file. No other umbrella was run. The local runner and logs are under
`target/corrections-1226/`; `31017-observed.tsv` covers the first 59 runs,
and the probe script also contains C7a, C7b and C8. The current build's
focused replay is in `31017-fixed-replay.tsv`.

Eleven reported failures were resolved in this step: ten correct results,
one safely unevaluated, no remaining crashes or timeouts among that fixed
subset. W3a was already correct and was replayed as a control.

| Reported input | Correction |
| --- | --- |
| W3b–d | Strip a coefficient generator only when its exponents are affine in the main degree on every term. The faulty scaling changed a cubic and yielded false ODE solutions. Each of the three solution branches for each hint passed independent numerical differentiation at three regular points. |
| W5c | Follow `acoth` through the interval using one-sided values at a zero of its argument. On `(0,1)`, its imaginary part is `-π/2`, not its value at zero. |
| W6c | Do not subtract the real-axis jump from an explicitly lifted `Ei`. Checked three windings at two points using independent numerical values. |
| W7 | The logarithm of a positive power sum differs from the dominant power times `log(x)` by a bounded term. Keep a symbolic choice of exponent rather than guessing the larger exponent. |
| W12b | Leave the balanced Meijer G boundary unevaluated unless continuity is established. This also intentionally replaces the one-sided answers at the boundary for two step-function parity cases. |
| W13 | Use the requested series order, not the exponent. On the active side, the exact polynomial in this example is `1 + 2*x + 2*x**2`. |
| C4 | Close only endpoints proved to be present; keep an unresolved endpoint in the other operand. The same rule fixes a parity case involving an open interval up to infinity. |
| C14 | Substitute into the condition first: a false predicate is already the empty set, irrespective of the base. |
| C15 | Remove zero generators before either Gröbner basis algorithm; they do not affect the ideal. |

Still wrong on the observed inputs: W9a–c report empty solution sets for
nonconstant eliminated equations over the complex numbers; W15 reports
membership in the integer ideal where only fraction-field membership was
established; C7a's arbitrary-parameter formula fails on the negative real
axis (for example `a=2`, `C1=1`, `x=-1`). C5a and C8 decline with
`NotImplementedError`; C12a raises `PrecisionExhausted`, and C13a–b raise
algebraic coercion errors. M3b and M4b exceeded ten seconds. These observations
were not changed. The other results, including the C2 and C11 formulas, still
need independent verification before their categories can be stated.

Verification for this step: 759 tests passed across the set, ConditionSet,
ring Gröbner, singularity and Meijer files; 202 passed across the root, branch
path, error-function rewrite and verified-limit files (one deselected).
No full suite was run, and nothing was pushed.
