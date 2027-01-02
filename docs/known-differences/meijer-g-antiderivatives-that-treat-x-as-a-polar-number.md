# Meijer-G antiderivatives that treat `x` as a polar number

Found by the CAS integration benchmark (Stewart #138), SymPy's own
`test_branch_bug` and `test_messy`, and sympy-Bela's comparisons. **Bela fixes
this one.** `_meijerint_indefinite_1` works as if `x` were polar (on the
positive real axis): it denests `sqrt(x**2)` to `x`
(`powdenest(..., polar=True)`) and reads the
`(x**3*exp_polar(I*pi))**(1/3)` hidden inside
`lowergamma(1/3, x**3*exp_polar(I*pi))` as `x*exp(I*pi/3)`. Unpolarified,
the result is an antiderivative only near the positive real axis:

```python
>>> integrate(exp(x**3), x)
exp(-I*pi/3)*gamma(1/3)*lowergamma(1/3, x**3*exp_polar(I*pi))/(9*gamma(4/3))
>>> integrate(1/(x*sqrt(x**2 + 3)), x)
-sqrt(3)*asinh(sqrt(3)/x)/3
```

The first is wrong for every real `x < 0` (`x = -3/11`: relative error
1.697) and off the axes (`x = -9/55 + 12*I/55`: 1.732); the second has the
wrong sign for every real `x < 0` (`x = -3/11`: 2; `x = -9/55 + 12*I/55`:
2). Bug 8's branch check declines (or, for a single expression, keeps only
as a last resort) many of these, leaving the integral unevaluated.

Bela now repairs such a result
(`crates/bela-core/src/integrals/meijer/repair.rs`) by one of four routes
that avoid the polar assumption, accepting the repaired result only when
every piece differentiates back to the integrand at every probe point
inside its own region (real and complex `x`, both rays, all quadrants):

- **Power substitution.** For `f = x**m*g(x**n)` with `n` dividing
  `m + 1` (the largest `n` dividing `m + 1` and every power of `x` in `g`,
  so `x**4/sqrt(x**10 - 2)` takes `u = x**5`), the substitution
  `u = x**n` gives `int u**k*g(u) du/n` with integer `k`; its
  antiderivative `H(u)` (meijerint's, or manualintegrate's when
  meijerint's is itself wrong, as for `1/sqrt(u**2 - 2)`) gives `H(x**n)`
  with no power of `x` ever denested.
- **Lower gamma polar factor.** `lowergamma(s, W) = W**s*g(s, W)` with `g`
  entire in `W`: the polar factor `W**s` is denested as meijerint intends,
  while `g(s, w) = w**(-s)*lowergamma(s, w)` (for the unpolarified `w`) is
  kept whole.
- **Logarithm over a linear factor.** For `f = k*log(u)/(a + b*x)` with
  `u = c*x + d` and `u0 = d - a*c/b` nonzero, `F = k*(log(u)*log(1 -
  u/u0) + polylog(2, u/u0))/b`. Its derivative is `f` by `log' = 1/z` and
  `polylog(2, z)' = -log(1 - z)/z` alone, so it holds on the whole plane.
  SymPy's results come from a splitting-point shift that writes
  `log(t - 1)` as `log(1 - t) + I*pi`, true on one half-plane only;
  `log(t)/(1 + t)` (Apostol #156) was declined by bug 8 and left
  unevaluated, and now gets `log(t)*log(t + 1) + polylog(2, -t)`.
- **Nested square root over a quartic.** For
  `f = k*sqrt(c*x**2 + d*S)/S`, `S = sqrt(a + b*x**4)`, `c**2 = b*d**2`:
  `F = k*d*atanh(sqrt(2*c)*x/W)/sqrt(2*c)` with `W = sqrt(c*x**2 + d*S)`.
  Differentiating uses only `W**2 = c*x**2 + d*S`, `S**2 = a + b*x**4` and
  `atanh' = 1/(1 - z**2)` (`W**2*(W**2 - 2*c*x**2) = d**2*a`), so it holds
  for every choice of the square roots. SymPy's `x*meijerg(...,
  x**4)/(4*sqrt(pi))` is right on the real line but only for
  `Abs(arg(x)) < pi/4` off it (Welz #14, #15).

The repair also runs when the derivative differs from the integrand only for non-real `x`
(`erf(x**3)`, `1/(x*sqrt(x**4 + 1))`). Results that are right everywhere
are not repaired and stay identical to SymPy's.

Witnesses (30 digits, relative error `|F' - f|/max(1, |F'|, |f|)`, SymPy
1.14's `integrate`):

| Integrand | Witnesses: error | Bela result |
|---|---|---|
| `1/(x*sqrt(x**2 + 3))` (Stewart #138) | `-3/11`: 2; `-29/11`: 0.240; `-9/55 + 12*I/55`: 2 | `Piecewise((-sqrt(3)*acoth(sqrt(3)*sqrt(x**2 + 3)/3)/3, Abs(x**2 + 3) > 3), (-sqrt(3)*atanh(sqrt(3)*sqrt(x**2 + 3)/3)/3, True))` |
| `exp(x**3)` | `-3/11`: 1.697; `-9/55 + 12*I/55`: 1.732 | `x*gamma(1/3)*lowergamma(1/3, -x**3)/(9*(-x**3)**(1/3)*gamma(4/3))` |
| `x*exp(x**3)` | `-3/11`: 0.463; `-3/7 - 5*I/7`: 1.732 | `2*x**2*gamma(2/3)*lowergamma(2/3, -x**3)/(9*(-x**3)**(2/3)*gamma(5/3))` |
| `exp(y*x**3)` (`y = 7/5`) | `-3/11`: 1.684; `-9/55 + 12*I/55`: 1.732 | `x*gamma(1/3)*lowergamma(1/3, -x**3*y)/(9*(-x**3*y)**(1/3)*gamma(4/3))` |
| `sqrt(x)*exp(x**2)` | `-17/11`: 1.414; `-9/55 + 12*I/55`: 0.723 | `3*x**(3/2)*gamma(3/4)*lowergamma(3/4, -x**2)/(8*(-x**2)**(3/4)*gamma(7/4))` |
| `exp(-x**3)` | `-3/11`: 1.732; `-9/55 + 12*I/55`: 1.699 | `x*gamma(1/3)*lowergamma(1/3, x**3)/(9*(x**3)**(1/3)*gamma(4/3))` |
| `exp(-x**4)`, `x*exp(-x**3)`, `x**2*exp(x**5)` | `-3/11`: 1.989, 0.482, 0.087; `-3/7 - 5*I/7`: 1.414, 0.810, 0.688 | the same form, e.g. `x*gamma(1/4)*lowergamma(1/4, x**4)/(16*(x**4)**(1/4)*gamma(5/4))` |
| `erf(x**3)` (SymPy's `test_branch_bug`) | complex only: `9/55 + 12*I/55`: 0.119; `-3/7 - 5*I/7`: 0.822 | `-2*x**4*gamma(2/3)*lowergamma(2/3, x**6)/(3*sqrt(pi)*(x**6)**(2/3)*gamma(5/3)) + 2*x*erf(x**3)*gamma(2/3)/(3*gamma(5/3))` |
| `1/(x*sqrt(x**4 + 1))` | complex only: `9/55 + 12*I/55`: 2; `-3/7 - 5*I/7`: 2 | `Piecewise((-acoth(sqrt(x**4 + 1))/2, Abs(x**4 + 1) > 1), (-atanh(sqrt(x**4 + 1))/2, True))` |
| `1/(x*sqrt(1 - x**2))` (SymPy's `test_messy`, `test_issue_4551`; inner integral of Apostol #86) | bug 8 table | `-acosh(1/sqrt(x**2))` |
| `asec(x)`, `acsc(x)` (Apostol #83, #84) | bug 8 table | `x*asec(x) - acosh(sqrt(x**2))`, `x*acsc(x) + acosh(sqrt(x**2))` |
| `asin(x)/x**2` (Apostol #86), `acos(x)/x**2` | bug 8 table | `-acosh(1/sqrt(x**2)) - asin(x)/x`, `acosh(1/sqrt(x**2)) - acos(x)/x` |
| `1/(x**3*sqrt(x**2 - 16))` (Stewart #132) | bug 8 table | `sqrt(1 - 16/x**2)/(32*sqrt(x**2)) - asin(4/sqrt(x**2))/128` (was manualintegrate's, for `x > 4` only) |
| `erfc(x**2)` | `-3/11`: 0.334; `-9/55 + 12*I/55`: 0.191 | `3*x**3*gamma(3/4)*lowergamma(3/4, x**4)/(4*sqrt(pi)*(x**4)**(3/4)*gamma(7/4)) - 3*x*erf(x**2)*gamma(3/4)/(4*gamma(7/4)) + x*gamma(1/4)/(4*gamma(5/4))` (Bela hung here before; see below) |
| `x**4/sqrt(x**10 - 2)` (Stewart #363) | bug 8 table | `log(2*x**5 + 2*sqrt(x**10 - 2))/5` |
| `1/(x*sqrt(x**8 + 1))` (Bronstein #3) | complex only: `9/55 + 12*I/55`: 2; `-3/7 - 5*I/7`: 2 | `log(sqrt(x**8 + 1) - 1)/8 - log(sqrt(x**8 + 1) + 1)/8` |
| `log(t)/(1 + t)` (Apostol #156) | `1/3`: 0.985; `29/11`: 0.988 (SymPy's four-piece result; declined by bug 8) | `log(t)*log(t + 1) + polylog(2, -t)` |
| `sqrt(x**2 + sqrt(x**4 + 1))/sqrt(x**4 + 1)` (Welz #14) | complex only: about 42% of random complex points | `sqrt(2)*atanh(sqrt(2)*x/sqrt(x**2 + sqrt(x**4 + 1)))/2` |
| `sqrt(-x**2 + sqrt(x**4 + 1))/sqrt(x**4 + 1)` (Welz #15) | complex only, as Welz #14 | `sqrt(2)*atan(sqrt(2)*x/sqrt(-x**2 + sqrt(x**4 + 1)))/2` |
| `sqrt(9*x**2 - 4)/x` (Stewart #134) | (SymPy's Meijer-G result declined by bug 8) | `2*asin(2/(3*sqrt(x**2))) + 3*sqrt(x**2)/sqrt(1 - 4/(9*x**2)) - 4/(3*sqrt(1 - 4/(9*x**2))*sqrt(x**2))` (was manualintegrate's, for `x > 2/3` only) |

Every Bela result above was checked at 400 random real and complex points
(and, for `exp(y*x**3)`, real and complex `y`): the largest relative error
away from the integrand's own singular points is below `1e-30`.

**Polar factors at the probes.** A result can keep `exp_polar` factors
where `unpolarify` leaves them, and `evalf` leaves `exp_polar(a)`
unevaluated once `Abs(im(a)) > pi`, so such probes are inconclusive. When
checking a repaired result, the probes now give polar factors their values:
`log(exp_polar(a)*w)` is `a + log(w)` with `log(w)` on the principal sheet
of `w` (what `expand_log(force=True)` gives), and a sum of polar numbers,
like the value of the whole expression, is the plain number,
`exp_polar(a)` contributing `exp(a)`; a polar argument of any other
function is left to `evalf`. SymPy's own results are still probed as
before. Applying the same rule to them repairs Timofeev #301
(`1/(x*(2*x**7 - 27)**(2/3))`: SymPy's `hyper` result is wrong at 80 of
150 random complex points, and the `u = x**7` repair is right at all 270
checked points), but also declines two parametric results kept today
(SymPy's `test_issue_10681` and `exp((x/2)**((-7)**c))`); that change
awaits review.

`integrate(erfc(x**2), x)` used to hang in Bela (not in SymPy, which
answers in 2.5 s with the wrong result above): the branch check probed
the antiderivative at `x = -97/7`, where its derivative sums to
`1 - erf(192) ~ 1e-16016`, and `evalf` raised its working precision to
~53000 bits to resolve that, evaluating `gamma(3/4)` to 16000 digits. The
probes now evaluate under a 4096-bit ceiling and skip any point that
needs more (`crates/bela-core/src/build/evalf_ceiling.rs`; ordinary
`evalf` is unchanged).

**Binomial repair.** For `f = k*x**m*(a + b*x**n)**p` with
`m + 1 + n*(p + 1) = 0`, `F = k*x**(m + 1)*(a + b*x**n)**(p + 1)/((m + 1)*a)`
is right on the whole plane off the cuts of `f` (its derivative uses only
`u**(p + 1) = u*u**p` for principal powers); like SymPy's generic results
it is not guarded for `a = 0`. meijerint's results there are wrong for `x < 0`:
`1/sqrt(1 + 1/x**2)` gets `sqrt(x**2 + 1)` (relative error 2 at 101 of 200
real points; Bela used to keep it as a last resort) and `1/sqrt(1 -
1/x**2)` gets `Piecewise((sqrt(x**2 - 1), Abs(x**2) > 1), (I*sqrt(1 - x**2),
True))`, both pieces wrong (Bela declined it). Bela now gives
`x*sqrt(1 + x**(-2))` and `x*sqrt(1 - 1/x**2)`, and `x*sqrt(a + b/x**2)/a`
for `1/sqrt(a + b/x**2)` (which meijerint gets right only for positive
parameters), each right at 600 real and complex points
(`crates/bela-core/src/integrals/meijer/repair_binomial.rs`). The same
repair corrects `integrate(1/(x**2 + y**2)**(3/2), x)`, SymPy's
`x/(y**3*sqrt(x**2/y**2 + 1))` (wrong for `y < 0`; SymPy's `test_old_issues`),
to `x/(y**2*sqrt(x**2 + y**2))`, and with it SymPy's `test_issue_10211`
double integral, `2*sqrt(1 + w**2/h**2)/h - 2/h` (odd in `h`, the integral
even), to `2*sqrt(h**2 + w**2)/h**2 - 2*sqrt(h**2)/h**2` (checked against
quadrature at `h = -0.7, 0.5, -2`); and `integrate(sqrt(x**2 - a**2)/x**4,
x)`, unevaluated before, is `(-a**2 + x**2)**(3/2)/(3*a**2*x**3)`. Both
guarded SymPy tests get reviewed `TEST_EDITS`.

An exact off-cut witness for `exp(x**3)` is `x = I`. There, `x**3 = -I`
and the lifted argument of `lowergamma` has angle `pi/2`. The gamma
recurrence reduces the derivative of the reference result, divided by
`exp(x**3)`, to `x**2/(x**3)**(2/3) = -1/2 - I*sqrt(3)/2`, not 1.
For the Bela primitive, `x*(-x**3)**(-1/3)` is locally constant on each
regular sector, and the gamma derivative cancels the remaining powers.

The `test_old_issues` adoption now also retains the defined `y=0` branch.
For `y != 0`, differentiating `x/(y**2*sqrt(x**2 + y**2))` gives the
original integrand off its cuts. At `y=0`, the primitive is instead
`-x/(2*(x**2)**(3/2))`: its derivative for `x != 0` is exactly
`1/(x**2)**(3/2)`. In particular, at `x=±1` this derivative is 1,
while substituting `y=0` into the old generic primitive is undefined.
At `x=1, y=-1`, the pinned SymPy primitive has derivative `-sqrt(2)/4`
instead of `sqrt(2)/4`. The updated guard checks both branches of the
corrected result on the original integrand.

**A lifted parameter.** For `(x + y + 1)*sqrt(x)` and `(x + y + 1)/sqrt(x)`, SymPy's
`meijerint_indefinite` gives sums with roots of `polar_lift(-y - 1)` and of
`1 + w*exp_polar(-I*pi)`. For `y > -1` and `x > 0`, `w` is larger than 1, and the
answer is right only for a square root that keeps the side of the cut that the polar
number has. `N` takes the principal value and gives the other sign: at
`y = 7/10` and `x = 3/10` the derivative evaluates to `-sqrt(x)*(x + y + 1)`. Bela
returns no answer that evaluates to a wrong value, so `meijerint_indefinite` gives
`None`, and `integrate` finds `2*x**(5/2)/5 + 2*x**(3/2)*(y + 1)/3` by another method.

**No wrong last resort.** A single expression without parameters that no
repair makes right is no longer an answer of `integrate`. SymPy's antiderivative of
`1/(x**2*sqrt(x**2 + sqrt(x**4 + 1)))` is a constant times
`hyper((1/4, 1/2, 3/4), (3/2, 3/2), exp_polar(I*pi)/x**4)/x**2`. It is even in
`x`, as the integrand is, so its derivative has the wrong sign for every
`x < 0`. Bela leaves the integral unevaluated. The same holds for an
answer of any other method if the value of its derivative differs from that of
the integrand at one of twelve real and complex points, on all sides of the usual
cuts and on them. SymPy's antiderivative of `sqrt(x**2 + sqrt(x**4 + 1))` is right on
the real line and wrong for a large imaginary part of `x`, so Bela gives it for
a real `x` only.
