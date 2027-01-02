# Meijer G antiderivatives whose branches do not differentiate to the integrand

The CAS integration benchmark found results whose derivatives differ from
the integrand within their stated conditions. sympy-Bela tries the next
integration method (`manualintegrate` or `heurisch`) when no valid region
can be established. If no method succeeds, the integral stays unevaluated.
`meijerint_indefinite` returns `None` or, when the derivative matches for
positive symbolic parameters, a result with the added condition: `Piecewise((F, cond & (a > 0)), (Integral(f, x), True))`.

`meijerint_indefinite` can return a result whose every piece fails
`diff(F, x) == f` somewhere inside its own (first-match) condition, so
choosing a piece (bug 6) cannot help. Two causes:

- **Polar parameters.** The lookup rewrite polarifies the matched constants
  atom by atom (`polarify(to, lift=True)` in `_rewrite_single`), so `a**2`
  becomes `polar_lift(a)**2` and `(a**2 - x**2)**(-1/2)` the G-function
  `meijerg(..., x**2/polar_lift(a)**2)/polar_lift(a)`; unpolarified, that
  is `asin(x/a)`, an antiderivative only for `a > 0`. Likewise
  `(c + x)**(1/3)` becomes `c**(1/3)*(1 + x/c)**(1/3)`, off by a cube root
  of unity for negative or complex `c`. With `a` positive or numeric SymPy
  is right (`a = -2` gives `asin(x/2)`); only symbols are mistreated.
- **HyperRep pieces wrong on both sides** (bug 6's mechanism, where neither
  piece survives): the `acosh` piece is right on `Abs(z) > 1` but the
  `True` piece uses `sqrt(x - 1) = I*sqrt(1 - x)` on part of `Abs(z) <= 1`,
  or both pieces fail; and the shifted `log(t)/(1 + t)` pieces use
  `log(t) - log(-t) = I*pi`, true only for `Im(t) > 0` and `t < 0`.

Witnesses (30 digits, relative error `|F' - f|/max(1, |F'|, |f|)`, each
away from the real and imaginary axes and inside the failing piece's own
condition):

| Integrand | SymPy 1.14 failing piece: witness, error | Bela result |
|---|---|---|
| `1/sqrt(a**2 - x**2)` (Apostol #87) | `asin(x/a)` (`True`): `a = -1, x = 1/3`: 2; `acosh` piece: `a = 1, x = 29/11 + I/3`: 0.81 | manualintegrate's `Piecewise((-I*log(-2*x + 2*I*sqrt(a**2 - x**2)), Ne(a**2, 0)), (x*log(x)/sqrt(-x**2), True))` |
| `(a**2 - x**2)**(5/2)` (Apostol #39) | `Abs(x**2/a**2) > 1`: `a = -14/11, x = -2`: 2 | manualintegrate's result (same `log` form) |
| `sqrt(x**2 - a**2)/x**4` (Stewart #133) | `Abs(...) > 1`: `a = -3/11, x = 4/11`: 2; `True` piece even for `a > 0`: `a = 51/7, x = 8/11 - 3*I/13`: 2 | unevaluated (`meijerint_indefinite`: the `Abs` piece under `a > 0`) |
| `x**2/(a**2 - x**2)**(3/2)` (Stewart #136) | `Abs(...) > 1`: `a = -1, x = 12/11`: 1.681 | branch-preserving logarithmic primitive below (`meijerint_indefinite`: the `asin` piece under `a > 0`) |
| `1/(x**2 + y**2)**(3/2)` (SymPy's `test_old_issues`; also the definite `test_issue_2975`, `test_issue_10211`) | `x/(y**3*sqrt(x**2/y**2 + 1))`: any `y < 0` (sign) | unevaluated (`meijerint_indefinite`: the same under `y > 0`) |
| `1/sqrt(x**2 - a**2)`, `1/sqrt(x**2 + a**2)` (Stewart #121, #152), `1/(x**2*sqrt(x**2 + 4))` (Stewart #119) | `acosh(x/a)`, `asinh(x/a)`: any `a < 0`; `-sqrt(1 + 4/x**2)/4`: any `x < 0` | manualintegrate's `log(2*x + 2*sqrt(...))` forms; `-sqrt(x**2 + 4)/(4*x)` |
| `(b + t)**(-a)` (SymPy's `test_indefinite_1_bug`), `sqrt(x)*(x + y)`, `(I*y*(x - y))**(1/3)`, `sqrt(tanh(y) - x**2)` (Bela comparisons) | parameter-polar: `b = -11/7`; `y = -9/7`; complex `y`; `y = -9/7` | the next method's result, e.g. `Piecewise(((b + t)**(1 - a)/(1 - a), Ne(a, 1)), (log(b + t), True))`, `2*x**(5/2)/5 + 2*x**(3/2)*y/3` |
| `x*(c + x)**(1/3)` (Stewart #306) | single piece: `c = -19/11 + 7*I/13, x = -2 - 10*I/13`: 1.732 | `-3*c*(c + x)**(4/3)/4 + 3*(c + x)**(7/3)/7` |
| `asec(x)`, `acsc(x)` (Apostol #83, #84; inner `1/(x*sqrt(1 - 1/x**2))`) | inner `True` piece: `x = 9/55 - 12*I/55`: 1.977 (`asec`), whole `acsc` result at `x = 9/55 - 12*I/55`: 0.944, `x = 1/3 - I/5`: 1.085 | unevaluated |
| `asin(x)/x**2` (Apostol #86; inner `1/(x*sqrt(1 - x**2))`, also SymPy's `test_messy`) | `True`: `x = 51/55 + 68*I/55`: 0.768; `x = -16/11`: 1.141 | unevaluated |
| `1/(x**3*sqrt(x**2 - 16))` (Stewart #132) | both: `Abs` piece at `x = 9/55 - 12*I/55`: 2 | manualintegrate's `Piecewise((acos(4/x)/128 + sqrt(1 - 16/x**2)/(32*x), x > 4))` |
| `x**4/sqrt(x**10 - 2)` (Stewart #363) | both: `Abs` piece at `x = 51/55 + 68*I/55`: 1.278; `x = -3`: 0.667 | `log(2*x**5 + 2*sqrt(x**10 - 2))/5` (bug 9's power substitution, `u = x**5`) |
| `log(t)/(1 + t)` (Apostol #156) | `Abs(t + 1) > 1` piece: `t = 9/55 - 12*I/55`: 1.140, `t = 7/2`: 0.981 | repaired (bug 9): `log(t)*log(t + 1) + polylog(2, -t)` |
| `sqrt(a + b*x)/x**2`, `1/(x**2*sqrt(a + b*x))` (Hearn #181, #186) | single expression, wrong for every `-a/b < x < 0` even with `a, b > 0`: `a = 7/5, b = 9/7`, `x = -3/11` and `x = -1/2`: 2 | unevaluated (no method answers) |
| `1/(r*sqrt(2*h*r**2 - alpha**2 - epsilon**2))` (Hearn #206; SymPy's result keeps `polar_lift`) | `h, alpha, epsilon = 7/5, 9/7, 11/7`: `r = -3/11`: 2; `r = -9/55 + 12*I/55`: 2 | unevaluated |
| `1/(x*sqrt(a**2 + x**2))` (Timofeev #53) | `-asinh(a/x)/a`: `a = 7/5`, `x = -3/11`: 2; `x = -9/55 + 12*I/55`: 2 | `Piecewise((-acoth(sqrt(a**2 + x**2)/a)/a, Abs((a**2 + x**2)/a**2) > 1), (-atanh(sqrt(a**2 + x**2)/a)/a, True))` (bug 9's substitution `u = x**2`) |
| `1/sqrt((x - I)**2 - 1)` (Bela `test_hyperexpand_formulae`) | `acosh` piece: `x = -9/55 - 12*I/55`: 1.268; `True`: `x = -51/55 + 68*I/55`: 2 | `log(2*x + 2*sqrt(x**2 - 2*I*x - 2) - 2*I)` |

For Stewart #136, `integrate` now keeps the original principal root
`S = sqrt(a**2 - x**2)`. The derivative of `x/S` is `1/S + x**2/S**3`.
For `a != 0`, add `I*log((S + I*x)/A)` with `A = sqrt(a**2)` to
cancel `1/S`. The logarithm adds no cut: if its argument were `-r`
with `r > 0`, then `S = -(r + 1/r)*A/2`, impossible for two nonzero
principal roots. At `a = 0`, use `(x/S)*(1 - log(S))` instead, since
`x/S` is locally constant and `diff(log(S), x) = 1/x` there. This
recovers the stored witness without assuming a sign for `a`.

Two exact derivative witnesses from the seed-883 replay:

- For `1/sqrt(a**2 - x**2)`, set `a = -1`. The default branch is active
  on `-1 < x < 1` and is `asin(-x)`, with derivative `-1` at zero. The
  integrand at zero is `1`.
- For `1/(x*sqrt(x**2 + 3))`, the reference expression is
  `-asinh(sqrt(3)/x)/sqrt(3)`. Its derivative at `x = -1` is `1/2`,
  whereas the integrand is `-1/2`.

Bug 9's repair (below) now answers several rows: `asec(x)`, `acsc(x)`,
`asin(x)/x**2` and `1/(x*sqrt(1 - x**2))` get closed forms right
everywhere, `1/(x**3*sqrt(x**2 - 16))` one right for every `x`, not
only `x > 4`, and `x**4/sqrt(x**10 - 2)` the `log` form.

A single expression with parameters (the Hearn and Timofeev rows) used to
be kept as `integrate`'s last resort, like a parameter-free one; it is now
declined like a Piecewise, as the rule below states, after bug 9's repair
is tried.

Every Bela result above that is not unevaluated was checked at 200 random
real and complex points (and parameter values, real and complex; the
`x > 4` result on its real region): the largest relative error is 0.

The fix extends `crates/bela-core/src/integrals/meijer/branch_check.rs`:
the probe set now covers symbolic parameters (positive, negative and four
complex quadrants, restricted to the symbols' assumptions; integer or
other unmodelled assumptions skip the check). A result is declined when a
piece is wrong inside its own region both at a decisive probe (non-real
`x`, parameters positive or non-real, so the integrand's own cuts never
decide) and at a real probe (real `x` and parameters, so the error matters
for real calculus), bug 6's rule cannot keep a piece valid everywhere, and
the result is a Piecewise or depends on parameters. Results whose pieces
are not demonstrably wrong are unchanged, and so are parameter-free single
expressions that are wrong (below): declining those would trade a classic
answer for an unevaluated integral when the right fix is in the formula;
`integrate` still tries its next method first and answers with such an
expression only when none succeeds (Stewart #119,
`1/(x**2*sqrt(x**2 + 4))`, gets manualintegrate's `-sqrt(x**2 + 4)/(4*x)`).
An error raised while evaluating at one probe makes only that probe
inconclusive. (It used to make the whole check inconclusive, keeping the
result, and a piece whose derivative the fast differentiator could not
take, such as manualintegrate's `Piecewise(...)/2`, counted as never
right; together these kept Timofeev #50 below.)

`meijerg` and `hyper` in a result are evaluated at the probes as their
`evalf` defines them: the argument is `w*exp_polar(I*b)`, `w` the
principal value of the rest; `meijerg` takes `b` as its branch, `hyper`
the number `w*exp(I*b)`. (Substituting first and calling `evalf` fails
where the polar factor gets distributed over a complex `w`.) A `meijerg`
that mpmath would sum as a divergent `p F (q-1)` continued analytically
(`p == q`, `|z| > 1`, `m + n != p`; seconds per value) is skipped at that
probe. Before, such results were never checked:

| Integrand | SymPy's result, error | Bela result |
|---|---|---|
| `x/sqrt(a**4 - x**4)` (Timofeev #50) | `Piecewise((-I*acosh(x**2/a**2)/2, Abs(x**4/a**4) > 1), (asin(x**2/a**2)/2, True))`: right for real `x` and `a`, wrong for non-real `x` (`x = 51/55 + 68*I/55`, `a = 27/35 + 36*I/35`: 1.79) | `Piecewise((-I*log(-2*x**2 + 2*I*sqrt(a**4 - x**4)), Ne(a**4, 0)), (x**2*log(x**2)/sqrt(-x**4), True))/2` (bug 9's substitution `u = x**2`, manualintegrate in `u`) |
| `asin(x)/(x**2 + 1)**(3/2)` (Charlwood #16; inner `x/(sqrt(1 - x**2)*sqrt(x**2 + 1))`) | unexpanded `meijerg` sum: `x = 3/11`: derivative `0.273 - 0.835*I` against `0.273` (central difference and symbolic derivative agree) | `x*asin(x)/sqrt(x**2 + 1) - asin(sqrt(2)*sqrt(x**2 + 1)/2)` |
| `sqrt(x + sqrt(a**2 + x**2))/x` (Hearn #203) | `sqrt(x)*hyper((-1/4, -1/4, 1/4), (1/2, 3/4), a**2*exp_polar(I*pi)/x**2)*...`: right for `re(x) > 0`, wrong for `re(x) < 0` (`a = 7/5`, `x = -41/11`: `-0.745*I` against `-0.135`) | unevaluated |
| `3/(u*sqrt(C1 + 6*u**3))` (SymPy's `test_nonlinear_2eq_order1`) | `-2*asinh(sqrt(6)*sqrt(C1)/(6*u**(3/2)))/sqrt(C1)`: wrong for real `u` with `C1 + 6*u**3 < 0`, e.g. `C1 = 7/5` | `Piecewise((6*atan(sqrt(C1 + 6*u**3)/sqrt(-C1))/sqrt(-C1), Ne(C1, 0)), (-6/sqrt(C1 + 6*u**3), True))/3` (was declined, unevaluated) |

| `besselk(n, x)`, `bessely(n, x)` (also with `2*x`, real `n`, or orders `log(z)`, `Abs(z)`) | `x*meijerg(((1/2,), ()), ((-n/2, n/2), (-1/2,)), x**2/4)/4` (`besselk`): right for `re(x) > 0`, wrong for `re(x) < 0` (`n = 7/5`, `x = -3/2 + I/3`: `0.300 + 0.171*I` against `-1.109 - 1.765*I`) | the form with Lommel functions below for a number `n`, unevaluated for a symbol |
| `Abs(2*x - 1)**cos(y)` (Bela `test_fuzz_campaign3_findings`) | nested `Piecewise`: the `(1 - 2*x)**(cos(y) + 1)*...` piece (`Abs(x) < 1/2`) is right, but the `True` piece `-2*x*meijerg(((0, cos(y) + 1), (cos(y)/2 + 1/2,)), ((0,), (-1, cos(y)/2 + 1/2)), 2*x)*...` is wrong for every tested real `x < -1/2`, real or complex `y` (`x = -130/97`, `y = -4/97`: derivative `-3.676` against `3.676`; 22 of 22 witnesses fail, all `x > 1/2` and `Abs(x) < 1/2` witnesses pass) | unevaluated |
| `(z*x**2 - 2)**(1/3)`, `(z*x**2 - 3)**(2/3)` | `2**(1/3)*x*exp(I*pi/3)*hyper((-1/3, 1/2), (3/2,), x**2*z/2)`: `z = 7/5`, `x = -12/5 + 3*I`: `0.289 + 2.752*I` against `2.239 - 1.626*I`; for real `x < 0` with `z*x**2 > 2` it gives the complex cube root | unevaluated |

The order-zero cases `besselk(0, x)` and `bessely(0, x)` also lose their
principal sheets. SymPy 1.14 returns a scalar multiple of `x*G(x**2/4)`
for both. Its derivative is even wherever both arguments are regular.
Under a half-turn of `x`, the principal continuation of `K_0` adds a
nonzero multiple of `I_0`, and that of `Y_0` a nonzero multiple of `J_0`.
To reproduce, call `integrate(besselk(0, x), x)` or
`integrate(bessely(0, x), x)` for an unconstrained symbol `x`; the same
expressions are returned by `meijerint_indefinite`. Numerical differentiation
at `x = -2 ± I/3` (off the cut), compared to the principal Bessel functions,
gives relative errors of about 1.010 for `K_0` and 1.356 for `Y_0` at both
points. Bela gives the form below; the Meijer-G helper returns `None` rather
than report the unguarded formula.

The same holds for every order, with a power of `x` as a factor, and for
`besselk(n, a*x**q)`, unless `a*x**q` stays in the right half-plane: SymPy's
`integrate(x*besselk(0, x), x, meijerg=True)` is
`x**2*meijerg(((0,), ()), ((0, 0), (-1,)), x**2/4)/4`, with a derivative that
lacks an imaginary part for `x < 0`.

Bela integrates a power times one Bessel function with the relations between
neighboring orders (DLMF 10.22.1), which give `-x*besselk(1, x)` here, or with
a Lommel function, an entire `1F2`:

```text
integrate(besselk(0, x), x) =
    x*besselk(0, x)*hyper((1,), (1/2, 3/2), x**2/4)
    + x**2*besselk(1, x)*hyper((1,), (3/2, 3/2), x**2/4)
```

This holds on both sides of the cut, for each integer power and order unless
the integral needs a logarithm, as for `besselk(0, x)/x`. That one stays
unevaluated.

Each Bela result was checked at 400 points (300 complex, 100 real; with
six real and complex parameter values): largest relative error `6e-36`.
SymPy's errors were confirmed with SymPy 1.14 itself.

Downstream, `dsolve` changes where these integrals feed it: SymPy's
`1st_homogeneous_coeff_best_08` now gets `log(f(x)) = C1 +
acosh(1/sqrt(x**2/f(x)**2))` from bug 9's `acosh(1/sqrt(u**2))`, which
`ode_sol_simplicity` ranks before the other hint's solution (47 against
93; SymPy ranks them the same way, but its own integral there is the wrong
Piecewise). The implicit solution satisfies the ODE where the
`indep_div_dep` substitution is valid, as SymPy's own result of that hint
does (both fail at about half of the real points). The third system of
`test_nonlinear_2eq_order1` gets a solution built from the `atan` form
above; neither it nor SymPy's satisfies the system at every point (SymPy's
`checksysodesol` for it is a FIXME). Both guarded tests get reviewed
`TEST_EDITS`.

**Mixed-sign parameters.** The probes used to give every parameter the
same direction (all positive, all negative, or all in one complex
quadrant), so a result right only when every parameter is positive went
undetected whenever the parameters could have different signs:

| Integrand | SymPy 1.14's result, witness | Bela result |
|---|---|---|
| `1/(x**2*sqrt(c + d*x**2))` (Rubi) | `-sqrt(1 + d*x**2/c)/(sqrt(c)*x)`: wrong sign for every real `x` with `c < 0 < d` (`c = -2.70, d = 1.41, x = 2.35`: 2) | `-sqrt(c + d*x**2)/(c*x)` |
| `(a + c*x**2)**(-3/2)` (Rubi) | `x/(a**(3/2)*sqrt(1 + c*x**2/a))`: likewise for `a < 0 < c` | `x/(a*sqrt(a + c*x**2))` |
| `x/sqrt(a + b*x**2)` | `sqrt(a)*sqrt(1 + b*x**2/a)/b`: 34 of 92 real and 56 of 200 complex random points (relative error 2) | `sqrt(a + b*x**2)/b` (manualintegrate) |
| `bessely(Abs(log(z/n)), y*(2*x + E)/3)` (`n < 0`; Bela `test_meijer_lifted_parameters`) | `(x + E/2)*meijerg(..., y**2*(x + E/2)**2/9)/2`, even in `y`: `y = -9/7, z = 11/7, n = -2, x = 3/11`: 1.93 | unevaluated |

The probes now add, for two or more real parameters, the assignments of
mixed signs (each parameter negative with the others positive, and the
reverse); at non-real `x` they are decisive. Such results get bug 8's
Conditional verdict (right when every parameter is positive). Before
answering under that condition, Bela tries rewriting the result: each
power `(N/D)**e` with an `x`-free denominator becomes `N**e*D**(-e)`, so
the polar parameter's powers combine
(`sqrt(c)*sqrt(1 + d*x**2/c) -> sqrt(c + d*x**2)`), and the rewrite is
used when it is right at every probe (`meijer/repair.rs`). `integrate`
answers with it only when its next method fails, so results that method
gave before are unchanged. Every Bela result in the table was checked at
200 real and 400 complex points with real parameters of random signs and
complex parameters: largest relative error `5e-41`.

**Polar factors at the probes.** `evalf` leaves `exp_polar(a)` unevaluated
once `Abs(im(a)) > pi`, so a probe of a result keeping such a factor (in a
`log`, or as a factor of a term) was inconclusive, and a result wrong there
went unseen. Repaired results already gave polar factors their values
(`log(exp_polar(a)*w) = a + log(w)`, a polar factor of a sum term or of
the whole value is `exp(a)`); SymPy's own results now do too:

| Integrand | SymPy 1.14's result, witness | Bela result |
|---|---|---|
| `r**2*(R**2 - r**2)**0.5` with `meijerg=True` (SymPy's `test_issue_10681`) | `0.333*R**1.0*r**3*hyper((-0.5, 3/2), (5/2,), r**2*exp_polar(2*I*pi)/R**2)`: odd in `R`, the integrand even, so wrong for every `R < 0` (`R = -2, r = 1/2`: relative error 0.97; `R = -1 + I, r = 1/2 + I`: 2) | `Piecewise((0.333*r**3*(R**2 - r**2)**0.5*hyper((-0.5, 1.5), (2.5,), r**2/R**2)/(1 - r**2/R**2)**0.5, Ne(R**2, 0)), (0.25*r**3*(-r**2)**0.5, True))`: even in `R` and right for both signs of `R`, for `Abs(r) > Abs(R)`, and for complex values |
| `exp((x/2)**((-7)**c))` (complex `c`; Bela `test_fuzz_table_findings`) | `2*exp(-2*I*pi*c)*...*lowergamma(exp_polar(-I*pi*c)/7**c, x**(7**c*exp(I*pi*c))*exp_polar(I*pi)/...)`: wrong even at real `x > 0` (`c = 1/3, x = 5/2`: 1.01; `c = -2/5 - I/4, x = 1/2`: 467), confirmed with SymPy's own `evalf` | unevaluated |
| `1/(x*(2*x**7 - 27)**(2/3))` (Timofeev #301) | `-2**(1/3)*gamma(2/3)*hyper((2/3, 2/3), (5/3,), 27*exp_polar(2*I*pi)/(2*x**7))/(14*x**(14/3)*gamma(5/3))`, inconclusive before | bug 9's `H(x**n)` repair: three `log(1 - 2**(1/3)*(x**7 - 27/2)**(1/3)*exp_polar(k*I*pi/3)/3)` terms, right at 270 real and complex points |

The guarded `test_issue_10681` gets a reviewed `TEST_EDITS` entry that
asserts the declined integral. Since the decimals in an integrand are
integrated as exact numbers, Bela has the answer in the table instead, an
accepted difference from that entry.

**Negative parameters at non-real `x`.** A probe with every parameter
negative and `x` non-real was never decisive, since the integrand can have
a cut there. Such a probe is now decisive where `probe_on_cut` finds the
integrand continuous, and a result found wrong only there gets the
Conditional verdict when it is right at every probe with positive
parameters:

| Integrand | SymPy 1.14's result, witness | Bela result |
|---|---|---|
| `x**2*(a + x**6)**(1/3)` | `a**(1/3)*x**3*hyper((-1/3, 1/2), (3/2,), x**6*exp_polar(I*pi)/a)/3`: `a = -1, x = 1/2 + 3*I/10` (the principal cube root of `a + x**6` has argument `-pi/3` where `Im(x**6) < 0`; the result keeps `pi/3`) | unevaluated (`meijerint_indefinite`: under `a > 0`) |
| `(a + x**6)**(1/3)`, `x*(a + x**6)**(1/3)` | `hyper` forms of the same kind | likewise |
| `x**2/sqrt(a + x**6)` | `asinh(x**3/sqrt(a))/3`: wrong for 87 of 179 real points with random-sign `a` | `Piecewise((log(2*x**3 + 2*sqrt(a + x**6)), Ne(a, 0)), (x**3*log(x**3)/sqrt(x**6), True))/3` (power substitution, below) |
| `x**2*sqrt(a + x**6)`, `x**8/sqrt(a + x**6)`, `x/sqrt(a + x**4)`, `x**3/sqrt(a + x**8)`, `x**2/sqrt(a + b*x**6)`, `x**2/sqrt(a - x**6)` | `sqrt(a)*x**3*sqrt(1 + x**6/a)/6 + a*asinh(x**3/sqrt(a))/6` and the like: right only for positive parameters | the same `log` form, e.g. `a*Piecewise((log(2*x**3 + 2*sqrt(a + x**6)), Ne(a, 0)), ...)/6 + x**3*sqrt(a + x**6)/6` |

Each SymPy result was checked right at 400 real and complex points with
`a > 0` (largest relative error `4e-41`).

Such a Conditional result is now also given bug 9's power substitution
(`u = x**n`, `n` the largest integer dividing `m + 1` and every power of
`x`), after the binomial repair: `x**2/sqrt(a + x**6)` becomes
`int du/(3*sqrt(a + u**2))`, whose manualintegrate antiderivative
`log(2*u + 2*sqrt(a + u**2))` is right for every `a` and `u` (its
derivative uses only `S**2 = a + u**2` for `S = sqrt(a + u**2)`), and
meijerint's own `asinh(u/sqrt(a))` is again Conditional. `integrate` uses
the result only when its next method fails, like the other Conditional
repairs. Each new result in the table was checked at 179 or more real
points with real parameters of random signs, 200 complex points with such
parameters and 200 with complex parameters: largest relative error
`3e-41`. The members of the family with `p` in ±1/3, ±1/4, ±3/4 (where
`u**k*(a + u**2)**p` has no elementary or manualintegrate antiderivative)
stay unevaluated.

Hunt 4 also refuted the literal mutation `integrate(1/sqrt(a**2 - x**(-2)), x)`.
Pinned SymPy 1.14.0 returns a piecewise expression whose default branch is
`x*sqrt(1 - 1/(a**2*x**2))/a`. At `a = -1, x = 2`, this branch holds on an
open interval (the other condition is `1/Abs(a**2*x**2) > 1`). Locally it is
`-sqrt(x**2 - 1)`, with derivative `-2/sqrt(3)` at 2. The integrand is
`2/sqrt(3)`, exactly the opposite. The native and aliased calls instead
returned `x*sqrt(a**2 - x**(-2))/a**2`, which differentiates to the integrand
where both are defined away from cuts. This is another witness of the sign
loss above, not a distinct root cause.

The exact replay for `x*(c+x)**Rational(1,3)` chooses `c=-2, x=3`.
The principal cube root of `c+x` is then 1. The reference primitive
separates the root into `c**(1/3)*(1+x/c)**(1/3)`: both bases are
negative, so their principal arguments add to `2*pi/3`. On a real
neighborhood of 3 this rotates the derivative by `exp(2*I*pi/3)`;
the reference derivative is therefore `3*exp(2*I*pi/3)` instead of 3.
Both Bela primitives passed exact differentiation with the unsplit root.

For `log(t)/(k+t)` with `k=1,2`, the exact replay uses `t=1-I`.
The active branch is `Abs(t+k)>1`; on its neighborhood the principal
logs obey `log(-t/k)=log(t)-log(k)+I*pi`. Differentiating the returned
logarithm and dilogarithm gives an extra `2*I*pi/(2-I)` for `k=1` and
`4*I*pi/(3-I)` for `k=2`. In the Bela primitive, differentiating
`polylog(2,-t/k)` cancels the `log(1+t/k)/t` product-rule term.

The exact replay also refutes the active `acosh` branches of
`x**4/sqrt(x**10-2)` at `x=-2` and `1/sqrt((x-I)**2-1)` at `x=-2+I`.
In each case the argument of principal `acosh` is real and less than
`-1`, where its derivative along the real branch is negative. The
integrand is positive. The Bela logarithm gives the correct local
derivative without replacing the principal square root with `acosh`.

For `1/(x**3*sqrt(x**2-16))`, the replay checks the default branch at
`x=-5`. It uses `1/x` in place of `1/sqrt(x**2)` in an odd function
of that argument, reversing the derivative from `-1/375` to `1/375`.
Both Bela interfaces retain the principal square root and pass.

At `a=-1, x=2`, the returned derivatives of `1/sqrt(a**2-x**(-2))`
and `sqrt(x**2-a**2)/x**4` are `-2/sqrt(3)` and `-sqrt(3)/16`,
respectively; the integrands have the opposite signs. On a neighborhood
of 2, the normalized radical is real and the prefactor retains the sign
of `a` instead of its magnitude. These are pinned-reference refutations;
the replay does not certify the competing formulas at `a=0`.

For `asin(x)/x**2`, an exact witness is `x=-2`. The default correction
`I*asin(1/x)` supplies derivative `-I/(2*sqrt(3))`, but the product
rule on `-asin(x)/x` requires the opposite correction. The reference
residual is `-I/sqrt(3)`. Both Bela primitives pass the regular-branch
check with the principal square root in `-acosh((x**2)**(-1/2))`.

For `(a**2-x**2)**Rational(5,2)`, specialize `a=-1` and use `x=0`.
The default branch is active on a neighborhood, and its square-root
normalizer is 1 at the center. The `asin(x/a)` term contributes `-5/16`
to the derivative and the remaining linear term contributes `-11/16`.
The derivative is `-1`, whereas the integrand is `+1`.

For the large-coefficient replay `1/(x**3*sqrt(x**2+C))`, with
`C = 2147483648`, let `c = sqrt(C)`. The returned combination of
`asinh(c/x)` and `sqrt(1+C/x**2)/x` is odd on the real line, so its
derivative at `x=-c` equals its derivative at `x=c`, namely
`1/(sqrt(2)*C**2)`. The integrand has the opposite sign at `-c`.

The historical inverse-cube radical replays also exercise `y=0`.
At `x=1, y=0`, the integrand is `1` (or `2` in the scaled mutation),
whereas the generic Meijer-G primitive and the previous Bela repair
both contain division by `y`. The Bela indefinite result now includes
the `y=0` primitive `-x/(2*(x**2)**(3/2))`, scaled as needed. Its
principal power must not be denested: it differentiates correctly on
both real half-lines. The earlier SymPy counterexample at `y=-1`
still refutes the generic reference formula.

The same two `a=-1, x=2` witnesses for `1/sqrt(a**2 - x**(-2))` and
`sqrt(x**2-a**2)/x**4` still refute pinned SymPy. The Bela repairs now
also preserve the finite derivatives `-I` and `1`, respectively, at
`a=0, x=1` by supplying a separate indefinite primitive on that branch.
