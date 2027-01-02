# Reciprocal-trigonometric zero candidates are undefined, not roots

SymPy 1.14 returns `FiniteSet(nan)` for `solveset(csc(x), x)` and
`solveset(sec(x), x)`. The existing pinned-master audit also observes that
outcome on `33ba4758`; this is not an automatically retiring 1.15 adoption.
The same defect occurs for the backlog's `csc(p*x)` with positive p and
`sec(log(x)/(Float('3.14159', 5)*q))` with rational q.

Independently of either solver, at any finite complex z,
`csc(z) = 2*I/(exp(I*z)-exp(-I*z))` and
`sec(z) = 2/(exp(I*z)+exp(-I*z))`. The exponentials are finite and the
numerators are nonzero constants. Thus neither function is zero wherever
it is defined; denominator zeros are poles, not roots. Composing the
argument cannot create a defined zero, including when an inner expression
is itself undefined. In particular nan is not a complex point and substituting
it into each original expression remains undefined.

sympy-Bela already returns `EmptySet` through its solution-domain validation.
`RECIPROCAL_TRIG_ZERO_CORRECTIONS` now records the exact four reviewed live
reference outcomes and corrected outputs; reference drift fails closed.
The regression preserves all three original backlog inputs, verifies the
exponential definitions independently, and retains ordinary sin/cos-zero
controls. These are new explicit regressions, not weakened copied upstream
tests, so `TEST_EDITS` in `just/reference/sympy_adoptions.py` is unchanged. See the
existing “Undefined reciprocal-trigonometric zero candidates” deliberate
difference in `docs/known-differences.md`.
