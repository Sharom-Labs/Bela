# A rational exponential limit reverses negative infinity

Pinned SymPy 1.14.0 returns `0` for both calls below:

```python
from sympy import Rational, Symbol, limit, oo

x = Symbol('x')
print(limit(Rational(2, 3)**x, x, -oo))
print(limit(Rational(3, 4)**x, x, -oo))
```

With `x = -t` and `t → +∞`, these functions become `(3/2)**t` and
`(4/3)**t`. Both grow without bound. Conversely, `(3/2)**x` tends to
`0` as `x → -∞`, but the pinned reference returns `oo`. Both sympy-Bela
interfaces give the expected limits. This is not an ambiguity about
`dir`: both directions in the API select the same infinite end.

Nesting a positive power does not change this defect: at `x -> -oo`,
`(100**(-x))**2` and its fourth-power mutant grow without bound.
With `x=-t`, they are exactly `100**(2*t)` and `100**(4*t)`.
Pinned SymPy returns 0 in both historical replays (`:1533`, seed 877);
both Bela interfaces return positive infinity. Raw seed:
`tests/py/fuzz/nested_rational_exponential_limit.json`.

The sign error also occurs with a symbolic base, for example
`limit(a**x, x, -oo, dir='+-')` with unconstrained `a`. Pinned SymPy
returns `exp(oo*sign(log(a)))`, which specializes to `oo` at `a=2`.
The original specialized function is `2**(-t)` for `x=-t`; its limit
is 0. The seed-877 witnesses include affine exponents `3*x+72` and
`3*x+69`, integer and rational base parameters, and reciprocal-square
bases `1/(c*z)**2` for `c=5,6`. For the latter, choose `z=k=1` in
`(1/(c*z)**2)**(2*x + log(k) - k)` to see the reverse error: the limit
is `oo`, not 0. A raw seed and mutant are replayed from
`tests/py/fuzz/symbolic_base_negative_infinity.json`.

Bela formerly used the correct sign but still returned an invalid
unconditional result: `exp(-oo*sign(log(a)))` gives `nan` at `a=1`,
where the original limit is exactly 1. Bela now leaves the affine
power limit unevaluated when a symbolic base can still be 1. After
specialization it evaluates the applicable germ.

The 2,000-case `limit-near-unit-exponential` campaign (seed 937) varied
the sign of the affine exponent and whether the positive rational base
was just above or below 1. All 1,000 negative-infinity inputs gave the
opposite answer in pinned SymPy; all positive-infinity controls passed.
For example, for `D = 2597446503482047521172380788692353025`,
`limit(Rational(D+1,D)**(6*x+5), x, -oo)` must be 0 because the base is
strictly greater than 1 and the exponent tends to negative infinity.
Pinned SymPy returns `oo`; both Bela interfaces return 0.

In historical record `:880`, use base `e**(3/4) + 1/2 + cos(1/3)`
and exponent `x/r`, with even integer `e` and real `r`. At `e=0, r=1`
the base is strictly greater than 1 (`cos(1/3) >= 1-1/18`), so the
negative-infinity limit is 0. Pinned SymPy's formula gives `oo`.
The `5/4` power mutation has the same witness. Both Bela formulas follow
the correct logarithmic ray on the defined domain `r != 0`. For negative
even `e`, the magnitude of the imaginary part of the base alone is
at least `2**(3/4)/sqrt(2) > 1`, so the modulus cannot degenerate to one.

Historical record `:1567` exposes a separate problem at zero exponent
slope: `limit((-2)**(I*x*y*z), x, -oo)` is 1 at `y=0, z=1`.
Pinned SymPy 1.14.0 returns a formula that specializes to `nan` from
multiplying infinity by `sign(0)`. Replacing the base with `-2-r` gives
the same witness at `r=0`. Both Bela interfaces previously returned
an unconditional formula too. They now retain the unevaluated limit
when this symbolic imaginary multiplier may vanish. The regression
checks both infinities and both base forms.

History record `:933` exposes the same zero-slope defect with a real
multiplier and a nonreal constant base. For real `r`, the result of
`limit(asin(pi)**(3*r*x), x, -oo)` in SymPy 1.14.0 specializes to
`nan` at `r=0`, although the input is identically `1` there. Replacing
`3` with `2` preserves the counterexample. Both Bela interfaces now
retain the unevaluated limit for this family rather than discard `r=0`.

The unit-base problem also occurs at a finite singularity. For positive
`p`, pinned SymPy 1.14.0 returns `exp(oo*sign(log(p)*bessely(y, 0)))`
for `limit(p**(bessely(y, x)/x), x, 0, dir='+')`. At `p=1, y=0`
this specializes to `nan`, although the power is exactly 1 for every
`x>0`. Historical record `:377` and its scale-three mutation replace `p`
by `(k-r)*Max(k,z)`; take `k=1, r=z=y=0`. Both Bela interfaces now
retain the unevaluated limit until the base is specified.
