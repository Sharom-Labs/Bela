# Investigated integral inconsistencies not fixed

- **`log(t)*sqrt(t)`** (Stewart #37, #57): now retains the
  [principal logarithm](logarithm-root-primitive-changes-principal-values.md)
  on the negative real axis.
- **Stewart #323** (`x*log(x)/sqrt(x**2 - 1)`): default `integrate` now
  [uses a primitive without a partial real chart](the-sec-substitution-restriction-in-manualintegrate-is-wrong.md).
  Earlier benchmark output interpreted a missing Piecewise branch as `0`.
- **`manualintegrate(x*asin(a*x), x)`** (listed here before as wrong for
  complex `a`): checked and not a bug. Its `log(-2*a**2*x +
  2*sqrt(-a**2)*sqrt(1 - a**2*x**2))/sqrt(-a**2)` term differentiates to
  `1/sqrt(1 - a**2*x**2)` for every `c = -a**2`, since
  `d/dx log(2*c*x + 2*sqrt(c)*sqrt(Q)) = sqrt(c)/sqrt(Q)` uses only
  `sqrt(c)**2 = c`; the whole result's derivative matches the integrand
  at 400 random complex `(a, x)` pairs (largest relative error 0).
- **Declined but still unevaluated** (bug 8 rows marked unevaluated and
  not repaired by bug 9): correct closed forms exist but no SymPy method
  produces them, e.g.
  `(x**2 - a**2)**(3/2)/(3*a**2*x**3)` for `sqrt(x**2 - a**2)/x**4`
  (Stewart #133). Stewart #136 is now answered by a
  [branch-preserving logarithmic primitive](meijer-g-antiderivatives-wrong-inside-their-own-region-with-no-piece-to-keep.md)
  that keeps `sqrt(a**2 - x**2)` intact. `log(t)/(1 + t)` (Apostol #156),
  listed here before, is now repaired (bug 9, logarithm over a linear factor).

- **Meijer-G results left as unevaluated G-functions** are now probed
  (bug 8, `meijerg` and `hyper` evaluation): Charlwood #16 is fixed and
  Hearn #203 declined (see the table there).
- **Checker artifacts** in the other Abbasi suites (Charlwood #18, #33,
  #35): results for `x > 1` only (bug 7's restriction), reported at
  `x < 1` by the benchmark checker as for Stewart #323.
- **`(a + b*x)*cosh(c + d*x)/x`** (Rubi 6.2.2 #5): not a bug. The checker
  substitutes `d = 0` into `-a*(-sinh(c)*Shi(d*x) - cosh(c)*Chi(d*x))`,
  which is `zoo` there (`Chi(0) = -oo`), and differentiates the infinite
  constant as 0; for `d != 0` the result is exact.
- **`zoo` degenerate pieces** such as `Piecewise((zoo*..., Eq(a, 0) &
  Eq(b, 0)), ...)` for `cosh(x)**3/(a + b*cosh(x))`, `sinh(x)**2/(a +
  b*cosh(x))`, `sinh(c + d*x)**2/(a + b*cosh(c + d*x))` and
  `sinh(x)**2/(a + b*cosh(x)**2)` (Rubi 6.2.5 #55, #170, #231; 6.2.7 #15):
  not bugs. Every such piece's condition makes the integrand's denominator
  vanish identically, so the integrand itself is `zoo` there; unlike bug
  21 there is no finite antiderivative to give.
- **Single parameter, wrong only when it is negative** (now fixed):
  `integrate(x**2*(a + x**6)**(1/3), x)` is
  `a**(1/3)*x**3*hyper((-1/3, 1/2), (3/2,), x**6*exp_polar(I*pi)/a)/3`,
  which uses `a**(1/3)*(1 + x**6/a)**(1/3) = (a + x**6)**(1/3)`, false for
  `a < 0` when `Im(x**6) < 0`: at `a = -1, x = 1/2 + 3*I/10` (`|z| < 1`,
  away from the `hyper` cut) its derivative is `-0.182 + 0.292*I` against
  `0.344 + 0.012*I` (SymPy 1.14's own `evalf`). The whole
  `x**m*(a + x**6)**p` family (`m` in 0..3 and -2, `p` in ±1/4, ±1/3,
  ±3/4, 2/3, 5/4) fails the same way. Bug 8's negative-parameter probes
  now detect these (`integrate` leaves them unevaluated), and the
  `p = ±1/2` members get the power substitution's `log` form.
- **`integrate((c + d*x)**m*uppergamma(3, a + b*x), x)`** (Rubi 8.6
  #179; now fixed, bug 27): raised `AttributeError:
  'LazyExceptionMessage' object has no attribute 'startswith'`. Inside
  `_rewrite_single`, `_mellin_transform` sorts conditions by a key holding
  `-oo < re(m) - 1`, whose truth value raises `TypeError`, and `cacheit`'s
  handler calls `startswith` on the lazy message. SymPy 1.14 raises the
  same error.
