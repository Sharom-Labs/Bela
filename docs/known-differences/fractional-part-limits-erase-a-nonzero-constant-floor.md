# Fractional-part limits erase a nonzero constant floor

The independent Arb comparison found a different limit from SymPy 1.14 in the original
legacy record `1794710114:9`. The project shrinker takes 80 attempts, cost 25
to 10, retaining:

```python
k = Symbol('k', integer=True)
r = Symbol('r', real=True)
limit(k**x * frac(x/r), x, 1, dir='+-')  # k/r in SymPy 1.14
```

Where 1/r is not an integer, fractional part is continuous nearby and the
correct generic expression is `k*frac(1/r)`, which native already returns.
This is not a branch convention: by definition frac(t)=t-floor(t). At the
recorded Arb witness k=1, r=-678/679, t=-679/678 is strictly between -2 and
-1, so floor(t)=-2. The true limit is 677/678, not -679/678: the difference
is exactly **2**. The 384-bit neighbourhood certificate encloses the
native-minus-reference discrepancy in `[2.0000 +/- 1.53e-5]` at h=2^-16.

The complete original has the same omitted-floor error. At its witness k=2,
r=1/1067, Arb proves 2900 < E/r < 2901. Its true limit is
`8536*(1067*E-2900)`, not `8536*1067*E`; the discrepancy is exactly
**-24,754,400**. Both witnesses are away from discontinuities. Statements of
the generic expression do not extend through integer fractional-part
boundaries or undefined parameter values; existing generic-parameter
protocol is retained, with no new global continuity assumption.

Original and actual shrunk wrong/right whole outcomes and rigorous statuses
are stable in fresh processes at hash seeds 0/1/42. Native passes the
neighbourhood checks; only the reference is Arb-proven wrong. Complete
existing-format records, `self-check` flags, witness points, precision,
reference-candidate metadata and shrink provenance are retained in
`tests/py/series/limits/data/self_check_frac_limit.json`. Independent exact floor
and Arb checks do not ask a second solver for the expected answer.
`FRAC_LIMIT_CORRECTIONS` pins only these two complete outcomes; unlisted
keys pass through and reference drift fails closed. No copied upstream tests
are edited and TEST_EDITS is unchanged. Verification passes: 52 focused,
4,104 narrow series pre-merge and 6,659 mandatory/related tests. One legacy
record is classified, not claimed as a new native fix.

Hunt 4 also independently refuted the minimized original and the literal
`x -> 3` limit-point variant with a common exact witness. For limit point
`a` in `{1, 3}`, set `k=1` and `r=2*a/3`. On both sides sufficiently near
`a`, `1 < x/r < 2`, so the answer tends to `1/2`; SymPy's missing-floor
formula evaluates to `3/2`. This refutes that formula without staking a
claim about the limit on fractional-part discontinuities.

A smaller reproducer, without the `k**x` factor, is
`limit(frac(E*x**2/r), x, 1, dir='+-')` with `r` real. Pinned SymPy 1.14
returns `E/r`. Specializing this claim at `r = 2` gives `E/2`, but the
original argument stays in `(1, 2)` on both sides of `x = 1`; the limit
is exactly `E/2 - 1`. There is a separate issue at `r = E`: the argument
is `x**2`, so the left and right limits are `1` and `0`. An unconditional
substitution into `frac` cannot certify the symbolic two-sided limit.

The reduced replay descriptor is
`tests/py/series/limits/data/fractional_part_parameter_hunt4.json`.
The seed-877 pre-fix replay refuted both sympy-Bela interfaces as well as pinned
SymPy on this original. In Bela the leading-term fallback discarded
`frac` when the argument's finiteness could not be established.


Historical record `:238` has a multiplier mutation replacing the
numerator coefficient 16 by 24 in `24*frac(E*x**2/r)/(k**x*r)`.
At `k=1, r=2`, its limit at `x=1` is `12*(E/2 - 1)` because the
floor is 1 throughout a neighborhood. Pinned SymPy 1.14.0 returns
`24*E/(k*r**2)`, which is 12 too large at this point. This witness
does not settle either Bela output over all parameter values.

The original multiplier 16 and the variant 24 also expose a different
pre-fix Bela error. With `k=1, r=E`, the argument `x**2` approaches 1
from opposite sides as `x` approaches 1. The left limit is respectively
`16/E` or `24/E`, and the right limit is 0. Bela substituted the center
inside `frac` and returned a formula specializing to 0, even for the
requested two-sided limit. A smaller reproducer is
`limit(2*frac(E*x**2/r), x, 1, dir='+-')`. The standalone fractional-part
jump guard now also inspects additive terms and multiplicative factors.

In history record `:1490`, the right-hand series of
`Mod(sinc(exp(x)), y)` at `x=1` freezes the floor term at
`floor(sinc(E)/y)`. Set `y=sinc(E)`: the quotient equals 1 at the
center but is strictly less than 1 just to the right. Indeed,
`pi/2 < E < pi`, so the derivative `cos(E)-sin(E)/E` is negative.
The correct constant term is `sinc(E)`, not zero. This also refutes the
unexpanded expression returned by SymPy 1.14.0. Both Bela interfaces now
report that the symbolic series is unsupported rather than freeze the
floor; specializing the divisor first gives the correct right-hand series.

Historical `nseries` record `:897` and its exponent-zero mutation
expose a related conditional divisor. At `k=7, y=z=p=o=1`, the
selected divisor is `EulerGamma*x`. For every sufficiently small `x>0`,
`Mod(1, EulerGamma*x)` is finite and lies in `[0, EulerGamma*x)`.
SymPy 1.14.0 instead uses the other branch's divisor, `EulerGamma/x`,
and retains `floor(zoo)` in the result. Before the fix Bela retained
the correct divisor but also used `floor(zoo)`. Both Bela interfaces
now reject the unresolved symbolic expansion; specializing the guard
first gives an accumulation enclosure on the shrinking-divisor branch.
