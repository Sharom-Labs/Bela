# Changes

What changed for users of sympy-Bela, newest version first. Wrong answers come first
in each version, with the versions that have them: check there whether a result
that you already have is affected.

## 0.1.9 (Unreleased)

### Wrong answers corrected

- **`NonElementaryIntegral`** kept its claim when it was changed: with
  `i = risch_integrate(a*exp(x**2) + 2*x, x)`, the part of `i.subs(a, 0)` that stays
  unevaluated still claimed to have no elementary antiderivative. After a substitution, a
  derivative with respect to a parameter, or any other change, it is a plain `Integral`
  now, except for a new name of a symbol. This is in every version before, and in SymPy.
- A number that `evalf` can't determine is no longer taken for neither positive
  nor negative.
- **`residue`** of a gamma or polygamma function at a pole with a symbolic number,
  such as `residue(gamma(z), z, -n)`, was 0. It is `(-1)**n/gamma(n + 1)`.
  Poles of `beta`, `binomial`, `ff`, `lowergamma`, `harmonic`, and `catalan` also
  have their residues, at numbers too: `residue(beta(z, w), z, -2)` was 0. A point
  that is a pole only for some values of its symbols, as `-n` of `gamma(z/2)`,
  raises `NotImplementedError` instead of giving 0.
- **`integrate`** lost the mass of a `DiracDelta` with an absolute value, `Max`,
  or `Min` in its argument, or with a scale of unknown sign, and gave 0.
  `DiracDelta(...).expand(diracdelta=True)` was 0 where not all roots are known.
- **`sympy.stats.P`** of an event with the absolute value or an even power of a
  function of several variables, such as `P(Abs(X - Y) > 1/2)`, was 0.
- **`nsolve`** rejects roots that contradict declared assumptions and retries from admissible starting points before reporting no convergence.
- **`rust_code`** casts integer operands when mixed with a floating-point power, even if the power has no realness assumption.
- **`evalf`** uses exact integration for Dirac delta terms instead of missing their mass in pointwise quadrature.
- Strict inequalities against an infinite endpoint now retain cases where an extended-real operand can equal the endpoint.
- **`solve`** can use Lambert W on equations with a positive rational exponential base.
- **`solve`** keeps scalar roots when the equation and unknown are supplied as singleton lists.
- **`subs`** preserves factor order when substituting matrices for noncommutative symbols.
- **Bessel asymptotics** keep the exact binary value of a floating-point order.
- **`trigsimp`** preserves the imaginary unit inside principal powers in Gröbner mode.
- **`atan`** uses the sign of the real part of a ray to choose its limit at infinity.
- **Mutable arrays** support entrywise conjugation and preserve their array type.
- **`uniq`** raises `TypeError` on a non-iterable input when iteration begins.
- **`collect`** retains a standalone series order term.
- **`Poly` and `PurePoly`** interpret a symbolic `Tuple` of coefficients
  in descending degree, just like a list. Dictionary monomial keys may
  also be symbolic tuples.
- **`nsolve`** now uses the selected named numerical method, including
  `bisect`, Newton variants, Muller, and false-position variants.
- **`solve`** no longer gives nonreal values to the real or imaginary components
  of a complex unknown. For example, `solve([x - 1, re(x) - 2], x)` gives `[]`.
- **`polys.polyconfig.using`** resets temporary polynomial settings even if
  the block raises an exception, restoring the previous values rather than
  the defaults.
- **`laplace_transform`** transforms differences of constants, exponentials,
  and cosines divided by time as a whole, giving the right half-plane of convergence instead of splitting
  the difference into divergent integrals.
- **`mellin_transform`** accounts for cancellation at zero in differences
  of decaying exponentials (including an exponential minus a constant).
- **`linprog`** honors bounds that permit negative coordinates, for single
  pairs, lists of pairs, and sparse dictionaries.
- **`solveset`** keeps all complex periods when equating exponentials of
  affine exponents and excludes spurious `nan` roots.
- **`zeta(s, oo)`** keeps an unknown order instead of assuming
  `re(s) > 1`; specializing to a real order below one gives `-oo`.
- **`log2(2**x)` and `log10(10**x)`** no longer discard the principal
  branch for an unrestricted exponent.
- **`elliptic_pi(n, z, 0)`** uses the tangent formula only where no pole
  lies before `z`, so later specialization no longer loses whole periods.
- **`measure_partial`** separates outcomes with different measured bit
  patterns even when their old integer labels collided.
- **`Dagger`** retains a formal power of a tensor product instead of
  receiving `None` from the unsupported power expansion.
- **`limit(log(...))`** checks which side approaches the negative real
  axis, rather than automatically choosing the value on the cut.
- **Power series with complex exponents** use the real part of the
  leading power to decide which correction terms belong in the expansion.
- **`hermite_prob(n, 0)`** retains the normalization needed when the
  degree is supplied after construction.
- **`lambdify(..., "math")`** returns π/2 for `acot` at either signed zero.
- **`dsolve(..., hint="nth_order_reducible")`** restricts sine charts to
  the principal slope of the reduced derivative equation.
- **`dsolve`** reports a checked first integral for inverse-linear
  logarithmic charts instead of admitting an incompatible Lambert W branch.
- **Definite logarithmic tails** retain the divergence at a pole even
  when the lower endpoint is supplied after integration.
- **`solve`** excludes a hyperbolic-tangent inverse whose sign conflicts
  with the specified domain of the unknown.
- **`diophantine`** retains signed and nonsquare multiples in the integer
  parametrization of the symmetric ternary quadratic `x*y + y*z + z*x`.
- **`dsolve`** keeps the principal radius in the first integral of radial
  equations with constant drift, rather than introducing a second sign.
- **`series` and `limit`** expose the simple pole of the lower incomplete
  gamma at each order 0, -1, -2, ..., so multiplication by the distance from
  the pole gives a regular expansion.
- **Ctrl-C** during an integral could make the program run on without end, with
  more and more memory, instead of stopping it.
- **`linsolve`** refuses nonfinite coefficients instead of returning tuples
  with an undefined coordinate.

### New

- **`integrate`** says by itself when there is no elementary antiderivative. Where no method
  finds an antiderivative, not even one with special functions, it looks for a proof, and
  returns a `NonElementaryIntegral` if there is one: for instance for
  `integrate(exp(a*x**2 + exp(x)), x)`. Before, this needed `risch=True`. It prints like an
  `Integral`; the new property `Integral.is_elementary` is `False` for it, and `None` for an
  integral of which nothing is known. The claim is for general values of the
  parameters. The proof gets a small amount of work, and more with
  `bela={"effort": "max"}`. There is no claim for definite integrals.
- **`integrate`** has answers for products of an exponential `exp(a*x + b)`, a polynomial,
  and `erf`, `erfc`, or `erfi` of `c*x + d`: `integrate(exp(x)*erf(x), x)` is
  `exp(x)*erf(x) - exp(1/4)*erf(x - 1/2)`. Where `a` or `c` may be zero, there is a case
  for it.
- `owens_t(h, a)`, Owen's T function of the normal distribution, which SymPy doesn't have:
  `from sympy_bela import owens_t`. It has exact values, both derivatives, numerical values
  to any precision for real and complex arguments, and `rewrite(Integral)`. `lambdify` uses
  `scipy.special.owens_t` for real numbers, and `sympify` and `parse_expr` read it.
- `integrate` has closed forms with `owens_t` for two families that had none:
  - `exp`, `sin`, `cos`, `sinh`, or `cosh` of a quadratic over a linear factor, such as
    `exp(x**2)/(x + 1)`, `cosh(a + b*x + c*x**2)/x`, and `cos(x**2 + x)**2/x`, and
    `f**(c/(a + b*x)**2)/x**2`.
  - `exp` of a quadratic times `erf`, `erfc`, or `erfi` of a linear term, also times a
    polynomial, such as `exp(-x**2)*erf(a + b*x)`.

  Definite integrals of these without parameters have closed forms too. With `risch=True`
  you still get the proof that there is no elementary antiderivative.
- **Numerical arrays:** `lambdify(..., modules="bela", broadcast_constants=True)` fills the broadcast input shape for constant results. The default scalar result is unchanged.
- **Numerical code generation:** Pass `sqrtm1_opt` to `codegen.rewriting.optimize` before calling `lambdify`, `ccode`, or `fcode` to avoid cancellation in `sqrt(u) - 1` for finite inputs near `u = 1`.

### Changed

- A `NonElementaryIntegral` is equal to the `Integral` with the same arguments, and has the
  same hash, so that code such as `integrate(f, x) == Integral(f, x)` works as before.

### Faster

- The greatest common divisor of polynomials over the Gaussian integers or rationals
  (`gaussian=True`, `extension=I`) takes the fast way for real polynomials. It takes
  about half the time off the proof that an integral isn't elementary.
- The first `integrate` of a process, which reads the integration rules, takes less than half
  of the work: the body of a rule is read when the rule first matches.
- `integrate` checks its answers faster, most of all long ones with square roots and elliptic
  integrals: some take a tenth of the work. Enclosures of a value evaluate narrow intervals by
  their midpoint and an error, with the elementary functions in fixed point, and the errors of
  the special functions in an answer are counted in one evaluation instead of one for each of
  them.
- Complex roots of polynomials of degree over 32, as in `solve` of trigonometric equations
  with high powers, are approximated by a certified iteration, as those of lower degree, and
  for all degrees it needs an exact analysis less often.

### Fixed

- `integrate` left integrals in an answer with several terms that it can find by themselves:
  `integrate(exp(x) + x*exp(x)*log(exp(x) - 1), x)` had `Integral(exp(x)/(exp(x) - 1), x)`
  in it, which is `log(exp(x) - 1)`. Each of them is tried once more now.
- `pprint` and `pretty` write a `NonElementaryIntegral` with an integral sign. It was
  plain text before.
- Parts of a computation that run on other threads keep the raised limits on work of
  `bela={"effort": "max"}`. They had the usual ones before.
- **`solve(..., particular=True)`** chooses values for the unknowns only, not
  for symbols in the coefficients.
- **`trigsimp(..., method="groebner")`** no longer raises `IndexError` on an
  expression with a radical in its denominator, such as `sin(x)/sqrt(y)`.
- **`solve`** with inequalities no longer gets stuck simplifying powers whose
  exponents may be infinite. Unsupported equations report `NotImplementedError`.
- **`hyperexpand`** uses the exact values of integral Float parameters when
  finding formulas that require integer shifts.
- **`laguerre`** uses the normalized confluent hypergeometric series for
  numeric values, including when power expansion asks whether a factor is real.
- **`evalf`** no longer drops a term when the available precision cannot
  distinguish its divisor from zero. It leaves the expression unevaluated,
  or reports insufficient precision with `strict=True`.
- **`besseli.rewrite("jn")`** constructs the spherical Bessel form directly,
  avoiding a recursive rewrite through the cylindrical function. Numerical
  evaluation handles the noninteger spherical orders that this produces.
- **`series`** at infinity handles reciprocal modified Bessel I functions by
  separating out the decaying exponential before expanding the reciprocal.
- **`solve`** rejects a reciprocal's formally infinite root before
  substituting it into the original equation.
- **`subs(..., simultaneous=True)`** replaces function classes without
  treating them as scalar expressions or revisiting newly inserted calls.
- **Sparse polynomial resultants** avoid spending the multiplication work
  allowance on products of zero coefficients.
- **`dsolve`** work limits now bound exact powers of rational numbers used
  while checking symbolic first-order solutions.
- **`evalf`** ignores an unmatched undefined function class used as a
  substitution key; an applied function remains a valid key.
- **`sympy.concrete.delta._simplify_delta`** is available to callers of
  the compatibility helper.
- **`sympy.integrals.transforms._fourier_transform`** accepts the caller's
  Fourier kernel normalization, including angular frequencies.
- Comparisons with a root of a sum of function values no longer expand its real
  and imaginary parts, which could take forever.
- **`evalf`** of `re(...)` or `im(...)` of a value beside a cut whose side can't
  be decided, and `complex` of functions of it, no longer run without end.
- **`sympy.stats`**: the probability space of a stochastic process is a `Basic`
  without importing `sympy.stats.stochastic_process` first.

## 0.1.8 (2027-01-01)

### Wrong answers corrected

- **`solve`** of several equations left out an equation that it could not solve or check:
  `solve([a*x - 1, (x**2)**y + x - 5], x)` gave `[(1/a,)]`, and `solve([x - a, sin(x) - b], x)`
  gave `[(a,)]`. Every solution is now put into every equation. One that fails for general
  parameters is not given, as before for `[x - a, x - b]`, so both are `[]`. Where it can't be
  decided, as for `[x - a, f(x) - 1]` with an unknown function `f`, `solve` raises
  `NotImplementedError`. This is in every version before, and in SymPy.
- **`solve`** ignored an equation without any of the unknowns: `solve([x - 1, a - b], x)` gave
  `{x: 1}`, and is `[]` now. This is in every version before, and in SymPy.
- **`solve`** forgot equations that contradict each other when there was another one that is
  not a polynomial: `solve([x + y - 1, x + y - 2, sin(x) - y], [x, y])` gave `[(x, sin(x))]`,
  and is `[]` now. This is in every version before, and in SymPy.
- **`solve`** gave `[]` for equations with a derivative or an integral that depends on the
  unknown, such as `f(x).diff(x) - 1` for `x`. It raises `NotImplementedError` now. This is
  in every version before, and in SymPy.
- **`solveset`** and **`solve`** divided by numbers that are zero in another form, or dropped
  them as factors: `solveset((log(6) - log(2) - log(3))*(x - 1), x)` left the condition
  `log(6) - log(2) - log(3) = 0` undecided beside `{1}`, and `solve` gave `[1]`. Every `x`
  is a solution: `solveset` gives all complex numbers, and `solve` gives `[]`, as for
  `solve(0, x)`. This is in every version before, and in SymPy.
- **`evalf`** of a sum could leave out a term with a divisor that cancels to a tiny number:
  `(pi + exp(-2*w)/(3 - 3*coth(w))).evalf()` with `w = Rational(8017, 63)` gave
  `3.14159265358979`, and is `2.97492598692313`. This is in every version before, and in
  SymPy. Because of it, `integrate` could also turn down a right answer with `acoth` of a
  `coth`, for some builds of the same version since 0.1.7.
- `Beam.max_bmoment` and `max_shear_force` gave a wrong largest value where the equation for
  it can't be solved, such as 0 on the whole of a beam with a load of a high order that has
  a symbol in it. They raise `NotImplementedError` now. This is in 0.1.7.
- `integrate(log(1 + 2*exp(I*x)), (x, 0, 2*pi))` was off by `2*I*pi**2`: an integration by
  parts that leaves an integral did not count the jumps of the part that it evaluates.
  With a parameter that decides whether there is a jump, the integral stays as it is.
  This is in 0.1.5, 0.1.6, and 0.1.7.
- The numerical value of `stieltjes(n, a)` was wrong for every `a` that isn't a positive
  number, such as `stieltjes(1, 1 + I)`. This is in every version before. An order above
  50 stays unevaluated there.
- `limit(polylog(3, sin(x)/x - Rational(1, 2)), x, oo)` gave `polylog(3, nan)`. A limit
  with `nan` in an argument of a function stays unevaluated now. This is in every version
  before, and in SymPy.
- `equals` of two equations gave `False` whenever their sides differ, also for
  `Eq(x, 0)` and `Eq(2*x, 0)`, which say the same. It gives `False` now where it finds a
  solution of one that isn't one of the other, and `None` where it doesn't. The same holds
  for `Ne`. This is in every version before, and in SymPy.
- `risch_integrate` and `integrate` could return a `NonElementaryIntegral`, a
  proof that there is no elementary antiderivative, for integrands that have one:
  `integrate(exp(x) + x*exp(x)*log(exp(x) - 1), x)` had one of `exp(x)/(exp(x) - 1)`, which
  is the derivative of `log(exp(x) - 1)`. Others were zero by a relation between constants,
  as `(2**m - exp(m*log(2)))*exp(x**2)` is. Every such claim now needs a second proof.
  Without one the rest is an `Integral`, which claims nothing. This is in all earlier
  versions, and in SymPy.

### New

- `integrate` has 20 more rules for symbolic powers:
  - `(a + b*cos(x) + c*sin(x))**n`, also times `A + B*cos(x) + C*sin(x)`, with `appellf1`.
  - `sin(x)**m/(a*cos(x) + b*sin(x))`, the same with `cos(x)**m`, and
    `(g*cos(x))**p*(a + b*sin(x))**m*(c + d*sin(x))`, also with `sin` and `cos` exchanged.
  - `log(f + g*x**2)/x` times `atan(c*x)` or `atanh(c*x)`.
  - `x**m*(d + e*x**r)**q` times `a + b*log(c*x**n)` or its square, with `hyper`.
  - `x**m` times two logarithms, of `x` and `d + e*x` or both of `d + e*x`, with `hyper`.
  - `(c + d*x)*(b*sin(e + f*x))**n`, the same with `cos` and with `sinh`, with `hyper`.
- `integrate(f, x, bela={"effort": "max"})` lets each method do up to 30 times as much
  work where plain `integrate` returns an integral unevaluated. The checks are the same.
  It can take minutes. `Integral(f, x).doit(bela={"effort": "max"})` does the same, and
  `doit` of an integral no longer ignores unknown options in `bela`.
- `integrate` has closed forms that Rubi doesn't know:
  - `(c + d*x)**m*(b*sinh(e + f*x))**n` with any whole `m > 0`, the same with `cosh`,
    and `(e*x)**(2*n - 1)*(b*sinh(c + d*x**n))**p`, with `hyper`.
  - Powers of `x` beside powers of `asinh` and `acosh`, such as `(a + b*asinh(x))**4/sqrt(x)`,
    and `(d + e*x**r)**q*log(x)**2/x`, with `hyper`.
- `risch_integrate(f, x)` and `integrate(f, x, risch=True)` prove for many more integrands
  that there is no elementary antiderivative, and then return a `NonElementaryIntegral`.
  Until now they gave up on trigonometric, hyperbolic, and inverse functions, on symbolic
  powers such as `(c + d*x)**m`, on roots, and on special functions: examples are
  `x*tan(x)`, `sin(x**2)`, `sqrt(x)/(a + b*exp(x))`, `1/(x*(a + b*sin(c + d*x)))`, and
  `erf(a + b*x)/x`. With parameters, the proof holds for general values of them. Special
  values can have an antiderivative, such as `m = 2` in `x**m*exp(x)`, so there is no proof
  with a symbol that is declared to be an integer or rational, nor where constants such as
  `exp(a)`, `a**m`, or `sin(a)` occur on their own. Where nothing is proved, they answer as
  before.

### Changed

- `integrate` gives a compact form with `lowergamma` for a long polynomial, times an
  exponential, whose expanded antiderivative would be long and lose its digits:
  the terms of the expanded form cancel each other, so that `evalf` of it
  could be wrong in every digit at 15 digits.
- Functions that use `solve` say what they can't find when an equation can't be solved:
  intersections and parameter values in `geometry`, and inverse transformations in
  `diffgeom` and `vector`. `nthroot` and `ratsimpmodprime` return what they have, and
  `rewrite(SingularityFunction)` leaves the function as it is.

### Faster

- `Expr.equals` decides numbers that have floats in them by their value. Before, it could
  take a minute to look for an algebraic proof for a complex one, also within `subs` and
  the constructor of `polylog`.
- `integrate` gives up much sooner on many integrals without an answer, such as products of
  symbolic powers of `x` and of trigonometric or hyperbolic functions: often in under a
  second, where it took 4 to 18 seconds.

### Fixed

- Limits of Bessel functions with a symbolic order have a value:
  `limit(besseli(p, x)*exp(-x)*sqrt(x), x, oo)` raised `TypeError`.
- These raised an error of the implementation, as in SymPy, and have a result now:
  `evalf` of `exp_polar(I*p)` and of a finite sum with a symbol; `sin`, `cos`, and `tan`
  of an `AccumBounds` with a symbol; the intersection of `Integers` or `Naturals` and an
  interval with a symbolic end; `eigenvals` of a matrix with a long float; `charpoly` with
  floats and `I`; `sqrt(-oo*Abs(x))`; `gammasimp` with a float; `solveset` of `(-2)**x - Rational(1, 4)`
  over the real numbers; `logcombine(log(p)*zoo)`; `nfloat` of a
  `Piecewise` with `And` or `Or`; and `solve` of a `Piecewise` that simplifies to one
  expression.

## 0.1.7 (2027-01-01)

### Wrong answers corrected

- `//` and `divmod` of an Integer and a Rational were one too low where the quotient is a
  negative integer: `Integer(-3)//Rational(1, 2)` gave -7, where it is -6, and
  `divmod(Integer(-4), Rational(4, 3))` gave `(-4, 4/3)`, where it is `(-3, 0)`. This is
  in 0.1.5 and 0.1.6.
- `//` by an Integer dropped the fraction of a Rational, float, or Decimal on the left
  first: `Rational(3, 4)//Integer(-1)` gave 0, where it is -1. This is in 0.1.5 and 0.1.6.
- `Min` and `Max` of nested `Max` and `Min` could drop an argument that counts:
  `Min(5, Max(x, Min(y, 3)), Max(4, z))` lost `Max(4, z)`. An integral with such limits
  was wrong after `subs`. This is also in 0.1.5, and in SymPy.
- `integrate(1/(2 + cos(x)), (x, 0, a))` with an undeclared `a` left out the jumps of the
  antiderivative: at `a = 4` it gave `-1.039...` for `2.587...`. It now has the
  value for every real `a`, with a `floor`. `1/(b + cos(x))` was wrong in the same way, and
  now has the conditions that it has for a declared real `a`. This is also in 0.1.5.
- `integrate((exp(a*x) - 1)/x, (x, 0, 1))` had an extra `-I*pi` for negative `a`, also for
  one declared real. This is also in 0.1.5.
- `integrate(log(3*exp(I*a*x)), (x, 0, 2))` with a real `a` was wrong where the argument
  of the logarithm turns past the negative axis, and for negative `a`. This is also in 0.1.5.
- Integrals of a `Piecewise`, `Min`, or `Max` with a condition on parameters alone were 0
  or wrong where the lower limit is above the upper one: `integrate(Min(r, s, x), (x, 2, 1))`
  was 0 for real `r` and `s`. This is also in 0.1.5, and in SymPy.
- `solveset` gave no solution for equations that are a polynomial in an exponential or a
  logarithm whose roots aren't all radicals: `EmptySet` for `exp(5*x) - exp(x) - 1` over
  the real numbers, which `x = 0.1546...` solves. It uses the `CRootOf` roots now, and
  gives a `ConditionSet` where the roots can't be found, such as with a parameter, or where
  the degree is above 500 (50 over the complex numbers). This is in 0.1.5 and 0.1.6, and
  in SymPy.
- `solveset` over the real numbers lost the solutions `pi + 2*pi*n` of trigonometric
  equations that it solves by the tangent of the half angle, such as
  `cos(x)**5 + sin(x)**3 + 1` and the expanded `(cos(x) + 1)*(sin(x)**5 - sin(x) - 3)`.
  This is in 0.1.5 and 0.1.6, and in SymPy.
- `solveset` over an interval lost solutions of a polynomial in one trigonometric function
  where the function's value isn't in the interval: `2*cos(x)**2 - cos(x) - 1` gave only
  `{0, 2*pi}` over `Interval(0, 10)`. This is in 0.1.5 and 0.1.6, and in SymPy.
- `solveset` over the real numbers lost negative solutions of equations in a root, which
  isn't real there: `cbrt(x)**2 - 2*cbrt(x) + 4` gave `EmptySet` for `-8`, where `cbrt(x)`
  is `1 + sqrt(3)*I`. Over an interval, many equations in a root raised `TypeError`. This is
  in 0.1.6, and in SymPy.
- `solveset` gave `EmptySet` for a constant that is zero in another form, such as
  `log(6) - log(2) - log(3)`. This is in 0.1.5 and 0.1.6, and in SymPy.
- `solveset` of a periodic inequality that holds wherever it has a value included the
  poles: `1/sin(x)**2 > 0` and `tan(x)**2 >= 0` gave all real numbers.
  `reduce_inequalities` gave `True` for the latter. This is in 0.1.5 and 0.1.6, and in SymPy.
- `solveset` of an inequality lost single points where a root is 0 or is multiplied by 0,
  such as `x = 0` in `sqrt(x)*sqrt(x - 1) >= 0` and `x*sqrt(x - 1) >= 0`.
  This is in 0.1.5 and 0.1.6, and in SymPy.
- **`solveset`** over the real numbers gave families with members that aren't real:
  those of `sin(exp(x))` held `log(0)` and logarithms of negative numbers. It also lost
  solutions of a power of a negative number. This is in every version before.
- **`solve`** lost the roots of equations with roots of two kinds, such as
  `-x**Rational(3, 2) + cbrt(3*x - 1)/2 + Rational(1, 2)`, for which it gave `[]`. This is
  in every version before.
- **`solve`** gave `[]`, no solution, for equations that it can't solve, such as
  `x**x - 2*x` and `cos(x) - x**2 - x`. It raises `NotImplementedError` now, also for a
  polynomial without radicals in a symbol, such as `a*x**5 - x + 1`. With algebraic
  coefficients, such as in `x**5 - sqrt(2)*x + 1`, it gives the roots as `CRootOf`. This is
  in every version before, and in SymPy.
- **`solve`** gave solutions that aren't real for a symbol declared real or positive:
  four for `r**4 + r + 1`. Where the assumptions of a number are open, its value decides
  now. `solveset` over an interval raised `TypeError` for the same reason. This is in every
  version before, and in SymPy.
- **`subs`** of an exponential in a power of another base had the exponent upside down:
  `(4**r).subs(exp(r), t)` with a real `r`. So `solve(4**r - 2*exp(r), r)` found no
  solution. This is in every version before.
- `P(Max(A, B) < Rational(1, 2))` was 0 for independent continuous variables, and so were
  `P(Max(A, B) > Rational(1, 2))` and the densities of `Max(A, B)` and `Min(A, B)`. For two
  uniform variables on [0, 1] they are 1/4, 3/4, `2*z`, and `2 - 2*z`. The density of
  another expression with `Max` or `Min` of several variables raises
  `NotImplementedError` instead of being 0.
- Expectations of five distributions: `E(X**2)` of `LogLogistic` was the mean, and a mean
  that is infinite was `nan`; `QuadraticU` had wrong moments and a wrong characteristic
  function, such as the variance 0; the mean of `Gompertz` had the wrong sign;
  `Kumaraswamy` had the support [0, oo) instead of [0, 1]; the mean of `Triangular` was
  `nan` with the peak at an end.
- `cdf` is 0 below the support and 1 above it for `Gompertz`, `LogLogistic`, `Maxwell`,
  `Levy`, `LogCauchy`, `LogitNormal`, `GaussianInverse`, `BoundedPareto`, `PowerFunction`,
  `WignerSemicircle`, and `VonMises`. It was the formula of the support, with values
  such as 9 or complex ones.
- The density of a discrete distribution is 0 for a number outside of its support:
  `density(Geometric('G', Rational(1, 3)))(0)` was 1/2.
- `piecewise_fold` took the value of a later pair where a `Piecewise` inside of another
  one has no value, and so did `integrate` and `solve`. That part is `nan` now. This is
  also in 0.1.5, and in SymPy.
- `simplify(Piecewise((0, x > 1)))` was 0, also where the `Piecewise` has no value. This
  is also in 0.1.5, and in SymPy.
- `N` of a function inside another one could take the wrong side of a branch cut, where
  the argument is real but written with imaginary numbers, such as in
  `elliptic_f(asin((1 - sqrt(3)*I)**3*exp(-Rational(9, 10))), Rational(1, 3))`: it gave
  `-2.896... - 2.028...*I` with all digits, where the value is `-0.571... + 2.028...*I`.
  The inner function now has the value of its cut. This is in 0.1.6; before, the imaginary
  part had no digits, and the real part could be wrong.
- `N` claims no digit of what depends on the side of a cut where it can't tell whether
  an imaginary part is zero, also for a function of that value and for a power such as
  `x**Rational(1, 3)` with `x = -2 + I*(sin(1)**2 + cos(1)**2 - 1)`, and `complex` raises
  an error. It chose a side by rounding error. This is in 0.1.5 and 0.1.6.
- **`N`** of a root or a logarithm of a real number written with complex exponentials,
  such as `tan(2).rewrite(exp)**Rational(1, 3)`, could take the wrong side of the cut.
  This is in every version before, and in SymPy.
- `N` of `zeta(s, a)` left out the terms beside zero where `a` is far to the left of it:
  `N(zeta(3, -Rational(1003, 10)))` gave `4.92e-5`, where it is `-34.4187...`. `sign`,
  `floor`, and comparisons, and `N` of `harmonic` and `lerchphi`, were wrong with it. Where
  `a` is below -65536, `N` now leaves the function as it is. This is in 0.1.5 and 0.1.6.
- `N` lost the smaller part of some values at an argument that is tiny beside 1:
  `N(acoth(Rational(1, 10**25)))` had the real part 0, where it is `1.0e-25`, and
  `N(lowergamma(I/10**50, 2))` had the real part `0.693...`, where it is `-0.626...`. This
  is in 0.1.5 and 0.1.6.
- **`hyperexpand`, `expand_func`, and `simplify`** combined powers in the argument of a
  hypergeometric function: `hyper([], [], sqrt(x**2))` gave `exp(x)`, which is wrong for
  negative `x`. This is in every version before, and in SymPy.
- **`rewrite`** of `Ei`, `Si`, `Ci`, `Shi`, `Chi`, `expint`, `besseli`, `besselj`,
  `besselk`, and `bessely` into each other held in a part of the plane only:
  `Ei(x).rewrite(expint)` was wrong for negative `x`. The short forms stay for positive and
  polar arguments, also for one with a polar factor such as `x*exp_polar(I*pi)`, and plain
  ones get the terms or factors that are missing. This is in every version before, and in
  SymPy.
- **`sqrtdenest`** gave another branch for roots with symbols: `sqrt(x - sqrt(x**2 - 1))`
  had the wrong sign for `x = -2`. It leaves a root whose signs aren't known. This is in
  every version before, and in SymPy.
- `Float("3.14159")**(Rational(3, 4)*(2**64 + 1))` was `6.16e+6878092275743480513`, where
  it is `1.454e+6878092275743480514`: a large fraction as the exponent lost digits. This is
  in 0.1.6 and before, and in SymPy.
- `series` dropped terms with fractional powers inside a function: for
  `sin(sqrt(x) + 1)` up to `O(x)` it gave `sin(1)`, without `sqrt(x)*cos(1)`. This is
  the same for `erf`, `gamma`, Bessel functions, and others, also in 0.1.5 and 0.1.6,
  and in SymPy. Some of these series raised `PoleError`, and have an answer now.
- `series` dropped terms that are larger than its `O` where the inner function
  starts with a fractional power: `1/(exp(sqrt(x)) - 1)`, `log(1 + exp(sqrt(x)))`,
  `acos(1 - sqrt(x))`. Some limits were wrong because of it.
- `series` gave only `O(x**n)` for powers whose exponent has the variable or a
  symbol, such as `x**(1 + x)`, `sin(x)**cos(x)`, and `(x + x**2)**a`.
- `series` of `log(log(x))` held an internal symbol.
- `series` of `sign` took every argument for a real one: for `sign(1 + I*x)` it gave 1.
  This is also in 0.1.5 and 0.1.6, and in SymPy.
- `limit` picked one case without saying so where the answer depends on the size of a
  parameter: `(x**a + x)/x**a` for `x -> oo` was `oo` for every positive `a`. It
  gives a `Piecewise` with the condition now, or `NotImplementedError` where it can't.
- Limits and series of roots and logarithms that come to the negative axis from
  below: `sqrt(-x**2 - I*x)` tends to `-oo*I` for `x -> oo`, not `oo*I`, and
  `log(-3 - I*x**2)` starts with `-I*pi`.
- Limits of differences of waves that come together, `sin(sqrt(x + 1)) -
  sin(sqrt(x))`, are 0 and not an interval. Limits of `x*(2 + sin(x))` are `oo`.
- `limit(log(sqrt((x - 3)**2)/3)/x, x, 0)` was 0, and is `-1/3`. Other logarithms of a
  root that comes to 1 had the same fault, also in 0.1.6, and in SymPy.
- `residue` gave 0 at some essential singularities (`x**2*exp(1/x)`), at some poles
  whose place is an irrational number (`1/(x**2 + x + 1)` at `exp(2*I*pi/3)`), and
  where the function has no residue (`sqrt(x)`, and `atan(1/x)`, whose branch cut goes
  through 0; for `atan(1/x)/x` it gave `pi/2`). It gives the right value, or
  `NotImplementedError`.
  These faults of `series`, `limit`, and `residue` are also in 0.1.6 and in versions
  before it.
- `Integral.principal_value` ignored jumps of the antiderivative if the integrand has a
  pole too, such as in `1/x + p/(2 + cos(x))` from -1 to `2*pi`. This is also in 0.1.6.
- `integrate(log(Abs(x)), (x, a, b))` with real limits has a value for `a = 0` or `b = 0`,
  or both, where its answer was `nan`. This is also in 0.1.6.
- The derivative of `meijerg` in a parameter dropped a part where the gamma functions
  of the other parameters don't cancel, such as in `meijerg([[x], []], [[0], []], 2)`.
  It is not evaluated there now. This is also in 0.1.5 and 0.1.6.
- The derivative of a `Piecewise` with a value at one point was wrong at that point:
  `Piecewise((0, Eq(x, 0)), (x, True))` is `x`, and had the derivative 0 at 0. It is 1
  now. This is corrected for polynomials, `exp`, `sin`, `cos`, `sinh`, and `cosh` of
  them. The fault is also in 0.1.5 and 0.1.6.
- `summation(1/k**2, (k, -oo, oo))` gave `zeta(2, -oo)`, which has no value. This is
  also in 0.1.5 and 0.1.6.
- `(AccumBounds(0, 1) + r*AccumBounds(0, 1)).subs(r, -1)` has numbers for ends, and not
  bounds: it is `AccumBounds(-1, 1)`. This is also in 0.1.6.
- `laplace_transform` of a damped oscillation times another function lost the frequency
  in a part of the result, such as for `exp(-t)*cos(t)*erf(t)`.
- `dsolve` of nonlinear systems of two equations of first order gave false solutions, such
  as `f = -2*exp(C1)/(C2*exp(C1) + x**2)` with `g = -2/(C1 + x**2)` for
  `f' = x*f*g, g' = x*g**2`, or mixed the branches of two solutions. Every solution is now
  put into the system. With initial conditions, such systems raised an error even where
  there is a solution. This is in 0.1.6.
- `dsolve` of a linear system in which one equation has no derivatives gave false solutions:
  `g = C2*exp(-x) + x - 1` for `f' = g, g = x` with the functions `[f, g]`. This is in 0.1.6.
- `dsolve` gave a solution of `y'' = 1/sqrt(y)` solved for `y` that is right only for some
  values of the constants; it now gives the relation that holds for all. The solution of
  `y*y'' - y'**2 = 1` has no jump any more where the slope is zero. This is in 0.1.6.
- `diophantine` with `syms` could give the values in the wrong order, such as for
  `diophantine(z - 2*x - 3*y, syms=(z, x, y))`, and with `permute=True` tuples that don't
  solve the equation, such as `(2, 0)` for `x**2 + x + y**2 - 2`. This is in 0.1.5 and
  0.1.6, and in SymPy.
- A coefficient such as `2*a`, a symbol with a rational factor, became 0 with
  `extension=`: `factor(x**2 + 2*a, x, extension=I)` gave `x**2`, and `cancel`, `apart`,
  `factor_list`, `sqf_list`, `Poly`, and `to_number_field` lost it too. They now raise the
  error that they raise for `a` alone. `minimal_polynomial(a/2, x, domain=QQ)` raises
  `NotAlgebraic`. This is in 0.1.5 and 0.1.6.
- `minimal_polynomial` of a rational number or a root times a root of -1 could be reducible:
  `minimal_polynomial(2*(-1)**Rational(1, 5), x)` gave `x**5 + 32`, which has the factor
  `x + 2`; it is `x**4 - 2*x**3 + 4*x**2 - 8*x + 16`. Such a multiple of the generator is now
  also accepted as an element of the field, as in
  `Poly(x + 2*root(-1, 5), x, extension=root(-1, 5))`. This is in 0.1.6.
- `count_roots` over a rectangle miscounted a repeated root on its edge:
  `Poly((x + 1)**2*(x - 5)).count_roots(-1 - I, 1 + I)` gave 1, and it is 2, as for a
  repeated root inside. A rectangle without width or height, such as from `-I` to `I`,
  now gives the count instead of an error. This is in 0.1.5 and 0.1.6.
- `nroots` gave wrong digits, or a complex pair, for close real roots of a polynomial with
  rational coefficients: for `(x - 1)*(x - 1 - Rational(1, 10**12))` it gave
  `1.0000000000005 - 1.35e-11*I` and its counterpart. It now checks the roots, and computes
  them again with more digits if they aren't good to the digits asked for. This is in 0.1.5
  and 0.1.6.
- **`nroots`** of polynomials with irrational coefficients and a repeated root showed
  wrong digits: `0.99999997...` and `1.00000002...` for `(x - 1)**2*(x - sqrt(2))`.
  This is in every version before, and in SymPy.
- `diagonalize`, `jordan_form`, and `eigenvects` took one eigenvalue in two forms for two,
  such as `log(6)` and `log(2) + log(3)`, or `sin(x)**2` and `1 - cos(x)**2`: they gave a
  singular matrix, or a vector with a division by zero. This is in 0.1.5 and 0.1.6, as are
  the next ones.
- `block_collapse(Inverse(BlockDiagMatrix(A, B)))` gave `BlockDiagMatrix(A, B)`, without
  the inverse.
- A slice of a matrix expression with a step lost the last row or column where the step
  doesn't divide the length: `MatrixSymbol('G', 4, 5)[:, ::2]` had 2 columns instead of 3.
- `(X**2)**S.Half` of a matrix `X` gave `X`, which is false where `X` has a negative
  eigenvalue. Exponents are multiplied only if the outer one is an integer.
- `OneMatrix(3, 3)**k` and `ZeroMatrix(3, 3)**k` stay powers unless `k` is known to be
  positive: for `k = 0` the value is the identity.
- `HadamardPower(2, C).T.doit()` is `HadamardPower(2, C.T)`; the transpose was lost.
- `ask` gave definite answers about matrix expressions where none follows: for slices of
  invertible, orthogonal, or unitary matrices, sums of matrices, block matrices, powers with
  an exponent that may not be real, and `OneMatrix(n, n)`. `OneMatrix(1, 5)` has full rank,
  and sums, inverses, transposes, and integer powers of Hermitian matrices are Hermitian.
- `Matrix.LUsolve` and `inv(method='LU')` with floats take the largest pivot: for
  `Matrix([[1e-20, 1], [1, 1]])` rounding errors gave a wrong solution.
- `condition_number` and `norm(-2)` of a matrix with more columns than rows counted
  zeros that aren't singular values, and gave `zoo` and 0 for full rank.
- `scalar_potential` ignored the scale factors of cylindrical, spherical, and other
  curvilinear systems: for the gradient of `r**2*theta` it gave `r*theta`. This is in
  0.1.6, and may be in versions before it.
- The second moments of area of a `Polygon` with its corners in clockwise order were
  negative. They are the ones of the figure now, in any order of the corners.
- `evolute` of an `Ellipse` taller than wide had a complex constant, so that no real point
  was on it.
- `cse`, and `lambdify` with `cse=True`, lost repeated arguments of unevaluated sums:
  `y + 2 + pi + (2 + pi + pi)`, made with `evaluate=False`, became `2*x0 + y` with
  `x0 = 2 + pi`, which has one `pi` too few. `cse` also took the exponent of an
  unevaluated `x*x` for a factor, so that `2*x*y` beside it became `x**2*y`. SymPy
  1.14 gives wrong values for the sums too. This is in 0.1.6 and before.
- `pycode`, and `lambdify` with the module `math`, left out the brackets around `frac`:
  `z*frac(z)` became `z*z % 1`, which is 0.25 at 1.5, and not 0.75. It is `z*(z % 1)`
  now. So did `lambdarepr` in powers. This is in 0.1.5 and 0.1.6.
- `lambdify` with an argument that has the name of a constant or function in the
  expression, such as `Symbol("pi")` beside `pi`, used the argument for both:
  `lambdify([Symbol("pi"), x], pi*x + Symbol("pi"))(2, 0.5)` was 3.0, and is 3.5707...
  now. The arguments get other names in the generated source there. This is in 0.1.6.
- `ccode` and `cxxcode` of `Mod(x, 3)` used `fmod` alone, which is negative for negative
  `x`, where `Mod` is not. They add the divisor where the signs aren't known to agree.
  This is in every version before, and in SymPy.
- `rust_code` puts a negative number with a method call in brackets: `(-2)**x` is
  `(-2.0_f64).powf(x)`. It was `-2.0_f64.powf(x)`, which Rust reads as `-(2**x)`. This
  is in 0.1.6.
- Generated C++ and NumPy code gives `pi/2` for `acot(-0.0)`, and not `-pi/2`.
- `ask(Q.nonzero(I*x), Q.complex(x))` was `False`, though the product is -1 for `x = I`.
  It is `None`, and `True` where the product is known to be real and not zero. This is
  also in 0.1.5, and in SymPy.
- `(1/log(-2*k)).is_zero` was `False` for a nonnegative integer `k`, which may be 0. It is
  `None`. This is also in 0.1.5, and in SymPy.
- `stirling(n, k)` is 0 for every negative `k`. It was 1 for `k = -1`, and raised
  `IndexError` from `k = -3` on, as in SymPy.

### New

- `integrate` finds integrals with undefined functions by the substitution of a product of
  their powers, also with their derivatives: for
  `(g(x)*f(x).diff(x) + f(x)*g(x).diff(x))/(4 + f(x)**2*g(x)**2)` it gives
  `atan(f(x)*g(x)/2)/2`.
- `dsolve` solves linear equations of an order above two with rational coefficients that
  have a factor of the first order, on the right or on the left, such as
  `x*y''' - y'' - x*y' + y = 1 - x**2`. It tries this after the other methods.
- `dsolve` solves linear systems in which some equations have no derivatives, such as
  `f' = g, g = x`, or in which the matrix of the derivatives is singular. It finds the
  functions without derivatives itself if there are as many functions as equations.
- `pdsolve` solves more equations of the first order: those whose characteristics are a
  Riccati equation with one solution that its terms show, such as
  `u_x + (f(x)*y**2 - a**2*x**2*f(x) + a)*u_y = 0`, and those with powers of functions as
  coefficients, such as `u_x + a*sin(b*x)**k*cos(c*y)**n*u_y = 0`, with an `Integral` in the
  solution where no closed form holds for `x` of either sign.
- `pdsolve` takes sources that are unknown functions of one linear form each, such as
  `u_xx - u_yy = f(x) + g(x + 2*y)`, where all derivatives in the equation have the same
  order and constant coefficients.
- `pdsolve` with `ics=` takes data on a plane `z = z0` for
  `u_z + (a*x + b*y)*u_x + (c*x + d*y)*u_y = g*u` with constant coefficients, such as the
  rotation `u_z + y*u_x - x*u_y = 0` with `u(x, y, 0) = x`.
- `inverse_laplace_transform` finds products of a root and a rational function with
  several poles, such as `1/(s*(s - 1)*sqrt(s + 2))`, which it left as they are.
- `N` gives a number for `hyper((1, 1, 1), (2, 2), -1)` and others with one more
  numerator parameter than denominator ones, where the argument has the absolute value 1
  or slightly more and is not near 1. It left them as they are.

### Changed

- A definite integral with parameters is compared with a quadrature for negative
  parameters too, where their sign isn't known, and isn't given if it is wrong for
  some. One that agrees for positive parameters was taken before.
- `lowergamma` and `uppergamma` of an order above 100 stay as they are; before, they
  became sums of as many terms, in which floats lose all digits. `expand_func` gives the
  sum.

### Fixed

- **Roots of products with a floating-point number**, such as
  `(0.125*sqrt(2)*gamma(Rational(1, 4))**2/sqrt(pi))**Rational(1, 4)`, never ended and
  filled the memory.
- **`dsolve`** solves Clairaut's equation for any function of the slope, such as
  `y = x*y' + 1/sqrt(y'**2 + 1)`.
- `ConditionSet(x, x > 1, Range(0))` is `EmptySet` and raises no `TypeError`.
- Constant and linear polynomials are factored modulo any large prime, such as in
  `Poly(3*x - 1, x, modulus=2**89 - 1).factor_list()`, which raised `NotImplementedError`.
- `solve` and `eigenvals` gave 0/0 for a cubic with a triple root whose coefficients
  hide a zero, such as `expand((z - 1 - sqrt(2))**3)`.
- `Matrix.project` uses the complex inner product: `Matrix([1, I])` projected on itself
  gave `nan`.
- `row_insert` and `col_insert` keep the shape of a matrix without entries:
  `Matrix(2, 0, []).row_insert(0, Matrix(1, 0, []))` has 3 rows.
- **`expand`** of a high power of a sum with noncommutative symbols, such as
  `(A + B)**(10**9)`, ended the process, also inside of `simplify` and `cancel`. A power
  with more than about 4 million terms now stays as it is.
- **`expand(M*K + M*L)`** and `expand(M*(K + L))` of matrix symbols raised `TypeError`.
  Only the method `expand` worked.
- **`is_extended_real`** of a secant or cosecant whose reciprocal is another function, such
  as `sech(x).rewrite(sec)`, raised `AttributeError`, and so did rewriting a power of a
  sum with it.
- **`TR8`** leaves powers of a sine or cosine above `2**20` as they are, where a list of
  all factors filled the memory.
- `lambdify(x, x + factorial(200), "bela")`, and any other expression with a constant
  beyond double precision, gives the ordinary function with a `LambdifyFallbackWarning`.
  It raised `OverflowError` in 0.1.6.
- `rust_code(sqrt(n))` with an integer symbol `n` is `(n as f64).sqrt()`. It raised
  `TypeError`, as in SymPy.
- A list that contains itself, or one nested very deeply, raises `RecursionError` in
  `Point`, `Circle`, and the other geometry classes, and in `postorder_traversal`. It
  ended the Python process.
- `ZZ[0]` raises `GeneratorsError`: a number is no generator. So `list(ZZ[x])` and
  `Matrix(ZZ[x])` end with this error, instead of never.
- `solve_triangulated` finds the generators when none are given, and raises `IndexError`
  when no equation is left. Both were internal errors.
- A `Permutation` of more than about four billion points raises `ValueError`, and
  `stirling` raises `MemoryError` where no memory holds the computation. They were
  internal errors. `stirling` can also be interrupted, and obeys a work limit.
- Ctrl-C and a work limit end `tribonacci`, `partition`, `euler`, `andre`, and `fibonacci`
  for very large indices. `fibonacci` and `bell` raise `MemoryError` where no memory holds
  the computation, such as for `2**62`.
- `factorial2` of a huge number stays unevaluated, as `factorial` does, where its value
  would have many millions of digits. It seemed to hang.
- `field_isomorphism_pslq` works for two rational numbers, which was an internal error.
- Domains and probability spaces of `sympy_bela.stats` made from something else, such as
  `IndependentProductPSpace(x)`, raise `TypeError`, and so does printing a `BaseVectorField`
  whose first argument is no coordinate system. They were internal errors.
- Moments of `LogNormal`, `StudentT`, `FDistribution`, and `GammaInverse` are computed from
  the density. `E` raised `NotImplementedError` since these distributions have no moment
  generating function.
- `entropy` of a finite variable with an outcome of probability 0 is a number, such as 0
  for `Bernoulli('B', 1)`. It was `nan`.
- `E(Zeta('Z', 2))` is infinite. It raised `PoleError`.
- `integrate(Min(x, 1/x), (x, 0, 3))` raised `TypeError`, as did other pieces whose
  condition has no value at an end of the range. It is `1/2 + log(3)`.
- `integrate(log(1 + I*x)/x, (x, 1, 3))` had a polar number in its `polylog`, for which
  `N` gave no number.
- A computation that reached an inner work limit could end with `RuntimeError`, from
  the values that stand in for what was not computed. Such an attempt counts as one
  without an answer now.
- Ctrl-C during such a computation gives `KeyboardInterrupt`, never `RuntimeError`.
- `simplify` of conditions such as `Eq(x, 0) & (1/x < 2)` raised `TypeError`.
- `refine(1/(1 - sqrt(2)))` raised `RecursionError`.
- `simplify(Xor(r**2 <= 1, r > 0))` raised `AttributeError`.
- `expand` and `factor` of a `Piecewise` with a condition such as
  `Eq(r*(r - 1), sqrt(2) - 2*r)` raised `RecursionError`, and `simplify` of one whose
  conditions compare two symbols `TypeError`.
- `expand_complex`, `re`, `conjugate`, and others of a sum with a `CRootOf` raised
  `PolynomialError`, and so did `solve(sqrt(x) + x**2 + 1/sqrt(x) - 4, x)`.
- Generated Python code gives `pi/2` for `acot(0)`, where it raised `ZeroDivisionError`.
- Comparing a number without a numeric value with another one could run without end:
  `abs((-0.3 + 1.5*I)**0.1666666*jn(Rational(-1, 6), 3*I/2 - Rational(1, 3)) + 1.5) < 1e-12`.
- `series` at infinity of a sum with a `Min` or `Max` beside a logarithm, such as
  `Min(x, c)/p - log(y)`, raised `ValueError`.
- `series` of a function of a very small power, such as `exp(x**Rational(1, 1000))`,
  raises `NotImplementedError` where it would need thousands of terms.
- `pdsolve` refused the wave equation with a large speed, such as `299792458`.
- `pdsolve` left the integral in the coefficients of the series for the heat, wave, and
  Laplace equations with `Abs`, `Min`, `Max`, `sign`, `Heaviside`, or `Piecewise` in the
  data. They have a closed form now where the corners are at known parts of the interval
  and the arguments are real. `Abs(x - I)`, for one, keeps its integral.
- `pdsolve` gave a long complex expression for `u_x + a*cos(k*x)*cos(n*y)*u_y = 0`. It
  returns a much shorter solution where it has one.

### Faster

- `gcd` and `factor` over algebraic extensions, such as `factor(f, extension=sqrt(2))`:
  the gcd is found modulo primes and checked by exact division. Before, its coefficients
  could grow without need, in one variable and even more in several.
- `resultant` of polynomials in one variable with rational coefficients, and of many dense
  ones in two or three variables with integer or rational coefficients. The latter are
  found modulo primes, as many as the size of the result needs. Sparse polynomials of
  high degree keep the algorithm that they had. In four and more variables some small
  ones take up to 0.02 seconds longer than before.
- **`factor`** sees at once that a cyclotomic polynomial such as
  `x**320 - x**240 + x**160 - x**80 + 1` is irreducible. It tried the products of its many
  factors modulo a prime, whose number grows exponentially.
- Factoring of polynomials with huge coefficients, and the search for perfect powers of
  huge numbers, count as work, so the methods of `dsolve` that have a limit keep it.
- Infinite sums such as `Sum(n**-21, (n, 1, oo)).doit()` no longer take time that grows
  steeply with the exponent.
- `stirling(n, k)` takes work for `k*(n - k)` numbers instead of `n**2/2`.
- `simplify(..., bela={"effort": "max"})` of short input that it doesn't change, such as
  `exp(p/(x**2 + 1))`: questions about the sign of `cosh` and gcds over the Gaussian
  numbers took most of the time.

## 0.1.6 (2026-12-31)

### Wrong answers corrected

- `Integral.principal_value` ignored jumps of the antiderivative: it gave 0 for
  `Integral(1/(2 + cos(x)), (x, 0, 2*pi))`, where the value is `2*sqrt(3)*pi/3`. An
  integral without a pole between finite ends now has the value that `integrate` gives.
  This is in every version from 0.1.0 to 0.1.5.
- `N` of a complex logarithm, and of `atan2`, claimed all digits of an angle where
  no digit of the argument is known, such as for `atan2(t, t**2)` with a sum `t` too
  small to represent. It claims none now. This is also in 0.1.4 and 0.1.5.
- `N` of a logarithm or a root on its cut lost the imaginary part, or the whole value,
  where the argument is negative but written with imaginary numbers next to a function,
  such as in `log((1 - sqrt(3)*I)**3*exp(-Rational(9, 10)))`: it printed `1.179... + 0.e+0*I`,
  without `pi*I`. It has all digits now. This is also in 0.1.5.
- `dsolve` puts solutions with a `Piecewise` and implicit ones into the equation too,
  and leaves out those that are false for all values of the constants and parameters.
  It gave two for `y'' = a*(y'**2 + 1)**1.5`, of which one has the wrong sign for every
  `a`, and a false relation for `x*y' = y + x/cos(y/x)**2`. A solution that is right
  for some values, or on a part of the line, stays.
- **`pdsolve`** ignored `ics=` without a word: with `ics={u(x, 0): sin(x)}` it
  returned the general solution. It uses the data now, or raises an error where it
  can't. This is in every version from 0.1.0 to 0.1.5, and in SymPy.
- **`pdsolve`** gave solutions that hold for one sign of a variable only: so for
  `y*u_x - x*u_y = u`, `y*u_x + x*u_y = x**2*u`, and `y*u_x + u_y = x`, all of them
  wrong for `y > 0`. Bela now puts each solution into the equation at points where
  the variables have either sign, and does not return one that fails. The
  same goes for the answers of SymPy's hints and of `hint="all"`. This is in every
  version from 0.1.0 to 0.1.5.
- Integrals of functions such as `sign(Abs(x) - p)` were wrong for a negative
  `p`, and those of `log(Abs(x - p))` from 0 to 1, or of `log(Abs(x))` from `p` to
  `q`, had no value where the singular point is between the limits. This is also in
  0.1.4 and 0.1.5.
- Integrals of a `Piecewise` whose condition has the variable of integration: an
  answer could still depend on that variable. The integral of `Heaviside(x - y**2)`
  over `y` and then `x`, both from -1 to 1, is `4/3` and no longer holds `y`.
  `simplify` made the same mistake with a `Sum` or an `Integral` of a `Piecewise`.
  Such an integral is also tried in another order of the variables now, where that
  can't change the value. This is also in 0.1.4 and 0.1.5.
- `diff` of an integral whose integrand jumps at a place that moves with the
  variable, such as that of `Piecewise((1, y**2 < x), (0, True))` over `y`, gave 0.
  It leaves the derivative unevaluated. This is also in 0.1.4 and 0.1.5.
- `Integral.transform` gave a wrong integral where the new variable has a pole
  between the limits, such as `1/x` from -1 to 1. It raises `ValueError`. This
  is also in 0.1.4 and 0.1.5.
- `with assuming(...)` left the facts before a wrong argument behind, such as
  `Q.positive(x)` of `assuming(Q.positive(x), [])`, so that they held for all later
  questions. This is in every version from 0.1.0 to 0.1.5, and in SymPy.
- `integrate` gave an answer for `sqrt(a + b/x)` with `a` and `b` declared positive that
  was wrong for negative `x`, also in 0.1.5. It gives
  `x*sqrt(a + b/x) + b*atanh(sqrt(a + b/x)/sqrt(a))/sqrt(a)` now. Without declared signs,
  the answer was right and is the same as before. The answers of the rules are checked
  at more points: on branch cuts and on both sides of them, between all singular points,
  and for parameters of any order of size.
- **`solve`** gave false solutions of systems with a root, a logarithm, or an inverse
  function that become linear without it: `solve([sqrt(x + y) + 2, x - y], [x, y])`
  gave `{x: 2, y: 2}`, and gives `[]` now. With a condition made of several, such as
  `solve([x**2 - 4, (x > 1) | (x < -3)], x)`, it found nothing. `reduce_inequalities`
  of a single `Or` or `And` was `False`.
- **`simplify`** of conditions lost those that hold at a single point:
  `(r**2 <= 0) & (r < 1)` gave `False`, and gives `Eq(r, 0)` now. Its negation
  gave `True`, and gives `Ne(r, 0)`. A `Piecewise` with such a condition lost its
  value at that point.
- **`simplify`** and **`exptrigsimp`** took a negative factor out of a root:
  `exp(x)*(E - 1)**Rational(1, 3)` gave `(-1)**(1/3)*(1 - E)**(1/3)*exp(x)`, which is
  another value. It stays as it is now.
- **`collect_const`** lost the order of noncommutative factors: `-A*B**2*A - B*A**2*B`
  gave `-(A**2*B**2 + B**2*A**2)`.
- **`simplify`, `powsimp`, and `powdenest`** lost a factor of a power:
  `(x**2*exp(sqrt(2)))**y` gave `2**(y/2)`.
- **`solveset`** over the real numbers lost solutions with an absolute value inside
  another: `Abs(Abs(x) - 1) - 5` had none, and has `{-6, 6}`.
- **`factor`, `factor_nc`, `separatevars`, and `combsimp`** lost terms with
  noncommutative symbols: `A*B - B*A + 1/A` gave `1/A`.
- **`cse`** gave commutative symbols to noncommutative parts, so that putting them
  back changed the order of the factors.
- `dsolve` gave false solutions for equations with a root of the derivative that
  solve it with the other sign only, such as `-sqrt(1 - x**2)` beside `sqrt(1 - x**2)`
  for `y = x*y' + sqrt(y'**2 + 1)`. It leaves them out where it finds them false on the
  whole real line, next to the point of an initial condition, or, without a constant,
  on one side of zero.

### New

- **`lambdify(args, expr, modules="bela")`** makes a function that runs on Bela's
  own evaluator, without generated Python code. Calls with single numbers of a long
  expression are several times faster than with `cse=True`. It takes every function
  that `N` can evaluate, and `Piecewise`, and elliptic integrals have the right value
  on a branch cut too. Where it can't do something, it gives a `LambdifyFallbackWarning` and
  the ordinary function. See [Fast numeric
  functions](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/numeric-functions.md).
- **`dsolve`** decides for linear equations of the second order with rational
  coefficients whether they have solutions in closed form, by Kovacic's algorithm,
  and gives them: for `y'' - 2*x*y' + 8*y = 0`, where it had a power series only,
  and for many equations that it refused. The same goes for Riccati equations
  through their linear equation. It needs no option. The method has the hint
  `2nd_linear_kovacic`, and the series are still there with
  `hint="2nd_power_series_ordinary"` and `hint="2nd_power_series_regular"`.
- **`dsolve`** solves many nonlinear equations of the second order that it refused:
  those without `x`, those homogeneous in `y`, those that keep their form when `x` and
  `y` change their scales, and those that are the derivative of an equation of the
  first order. Examples are `y*y'' = y'**2 + 1` and `y'' + 2*y*y' = 0` with
  `y(0) = 0` and `y'(0) = 1`, which gives `tanh(x)`. It needs no option. The method
  has the hint `2nd_nonlinear_reducible`.
- **`dsolve`** solves many equations of the first order that it refused, that took
  very long, or for which it gave a power series only: those that keep their form
  when the plane is moved, scaled, or rotated, such as
  `x + 3*(x + y)*y' + 2*y = 1`, those of Clairaut in any form, with their envelopes,
  and those that a product of powers as an integrating factor, a new function
  `y = s(x)*z + h(x)`, or a particular solution of an equation of Riccati solves. It
  needs no option. The power series is still there with `hint="1st_power_series"`.
- **`pdsolve`** solves many more kinds of equations. It knew linear equations of the
  first order in two variables only, as SymPy does. Where that method has a right
  answer, the answer keeps its form. New are:
  - linear and quasilinear equations of the first order in two and more variables,
    such as `u_x + u*u_y = 0`;
  - nonlinear equations of the first order, by complete integrals with the constants
    `C1`, `C2`, and so on, such as `u_x**2 + u_y**2 = 9`;
  - linear equations with constant coefficients whose operator is a product of
    first-order factors, such as the wave equation, with arbitrary functions
    `F`, `G`, `H`, and so on;
  - some linear equations of the second order that are of the first order for a
    derivative of `u`;
  - initial data with `ics=`, and the heat, wave, and Laplace equations with
    conditions at the ends of an interval.

  Where an equation has several solutions, `pdsolve` returns a list. See [Partial
  differential
  equations](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/partial-differential-equations.md).
- **`integrate`** changes the variable for roots inside roots, until at most one
  root is left: `sqrt(1 + sqrt(x + 1))`, `sqrt(x + sqrt(x**2 + 1))/x`, and
  `x**2*(c*x**2 + d*sqrt(a + c**2*x**4/d**2))**p` have an answer now.
- **`integrate`** uses the signs of symbols that are declared positive or
  negative. For positive `a` and `b`, `1/sqrt(a - b*x**2)` gives
  `asin(sqrt(b)*x/sqrt(a))/sqrt(b)`, and answers with elliptic integrals often
  lose a factor. With other symbols the answers stay the same.
- `integrate` writes trigonometric and hyperbolic functions as exponentials where
  its other rules have no answer, and gives the result in real form. It solves
  products such as `csc(x + a)*sec(x + b)` and `coth(x)*csch(x + a)`, and
  functions of inverse functions such as `sin(2*acsc(a + b*x))**2`. Some answers
  that filled pages are a line or two now.
- **`simplify(expr, bela={"effort": "max"})`** returns the shortest form that all
  simplifying functions find together, on the whole expression and on its parts.
  For example, `(2*x + 3)/(x**2 + 3*x + 2)` gives `1/(x + 2) + 1/(x + 1)`. It is never
  longer than the result of plain `simplify`, and takes longer to find.
  `{"full_simplify": True}` now means the same. See [Differences from
  SymPy](https://github.com/Sharom-Labs/Bela/blob/main/docs/differences-from-sympy.md).
- **`integrate`** has 384 more rules, for integrands that the rules of Rubi leave
  open: products of three square roots of quadratics in `x**2`, or of one of them
  and of a quartic, such as `sqrt(a + b*x**2)/sqrt(1 - x**4)`; trigonometric
  functions of two angles, such as `csc(x)*csc(x + a)**2`; exponentials with
  powers of two trigonometric or hyperbolic functions; logarithms with
  quadratics; and powers of `c + d*sqrt(a + b*x**2)`. The rules
  come from [OSR-Lean](https://github.com/Sharom-Labs/OSR-Lean), which has a
  proof of each. Where Rubi alone has an answer, it stays the same.
- **`integrate`** integrates `polylog(2, u)`, also times a power of `d + e*x`, where
  `u` is a quotient of polynomials of degree 2 at most: `polylog(2, x**2 + 1)`,
  for example. Ben Ruijl proposed the [rule](https://github.com/RuleBasedIntegration/Rubi/issues/63)
  for Rubi.

### Changed

- **`simplify` tries more**: it also factors polynomials, also inside of roots and
  other functions, rationalizes and denests numbers, and recognizes numbers that
  are exactly zero. For example, `sqrt(a**2 + 2*a*b + b**2)` gives `a + b` for
  positive symbols, and `1/(sqrt(2) + sqrt(3))` gives `sqrt(3) - sqrt(2)`. The
  result is never longer than before by the measure in use. Code that compares the
  result with an expanded form, as `simplify(e) == x**2 + 2*x + 1`, can need a
  change.

### Fixed

- `round` and `int` of a number that is real, but not known to be, such as
  `round(sqrt(2 - exp(I) - exp(-I)))`, crashed the process. This is in every version
  from 0.1.0 to 0.1.5; SymPy ends with a `RecursionError`.
- `dsolve` returns all solutions that meet an initial condition, if it sees that each
  solves the equation there: two lines for `y = x*y' + y'**2` with `y(0) = 2`. It said
  that there were too many.
- `N` gives a number for `hyper` of a polar number past the unit circle, and for a
  sum with a polar number in it. It left both unevaluated, so an answer of `integrate` such as
  `x*hyper((-1/2, 1/4), (5/4,), x**4*exp_polar(2*I*pi))` had no value for `x = 2`.
- `integrate` leaves `x**(10**9)*tan(x)` and similar integrals as they are. It raised
  `NotImplementedError`. This is an old fault.
- `integrate(1/(cos(10**5*x) + cos(x)), x)` took minutes and gigabytes of memory, for a
  polynomial of that degree. This is an old fault.
- `integrate` gives up fewer right answers. Where the check of an answer ran out
  of work and nothing spoke against it, the answer was dropped; now it is checked
  for longer, more strictly.
- `integrate` applies rules that it left out because of a missing condition:
  `log(c*(b*x**n)**p)**2`, `(a + b*log(c*(d*(e + f*x)**m)**n))**4`, and
  `x*F**(c/(a + b*x)**2)` have an answer now.
- `integrate` solves products such as `(c + d*x)*cos(a + b*x)*cot(a + b*x)` and
  `(c + d*x)**3*sin(x)**2*tan(x)`, `exp(x**2)*sin(a + c*x**2)`, and
  `(a*cos(x) + b*sin(x))**(5/2)`.
- `integrate` solves many more integrals with nested exponentials and logarithms,
  where the Risch algorithm gave up or took very long. It also knows now that
  constants such as `log(4)` and `log(2)`, or `exp(9/2)` and `exp(1/2)`, are
  related.
- Some integrals ran on for minutes, took many gigabytes of memory, and could not be
  interrupted: so that of `(4*exp((5 - x**2)/x))**(exp(5*E*x) - 5)` times a factor.
  Products of polynomials in several variables now ask for an interrupt, and count
  as work where Bela limits the work of a method.
- The heuristic method of `integrate` and `heurisch` built any number of terms
  before it gave up, for minutes and with gigabytes of memory. It estimates the
  number first now.
- Multiplying out sums inside `integrate` and other methods with a limit on their
  work ends before the terms fill the memory.
- Arithmetic of rational functions with `I` failed for some fractions such as `I/4`,
  which left integrals unevaluated.
- `N` of an elliptic integral has digits in more cases where the amplitude is
  exactly on a branch cut, such as in antiderivatives with square roots. It gave
  `0.e+0`, which says that no digit is known. `integrate` finds more answers with
  elliptic integrals for the same reason.
- `dsolve` failed with `TypeError` or `AttributeError` for some nonlinear equations of
  the second order without `y`, such as `(x**2 + 1)*y'' + y'**2 + 1 = x`. It raises
  `NotImplementedError` now when it finds no solution.
- Sorting terms with decimal numbers could stop with an internal error ("does not
  correctly implement a total order"), as in some calls of `dsolve`: an exact number
  and an equal decimal had the same place.
- `dsolve` no longer stops with an internal error where a solution is an identity, as
  for `y' = 1/(x**2 + y**2)` with `y(0) = 0`, or where its short form gave a name to
  one case of a `Piecewise`.
- `pdsolve` failed with `IndexError` for some equations with functions as
  coefficients, such as `f(x)*u_x + g(y)*u_y = 0`.
- `Integral.principal_value` works for functions with infinitely many poles, such as
  `tan(x)`, and `Integral.transform(x, -y)` finds the new limits.
- `integrate` of functions such as `Abs(sin(p + y))`, `Abs(cos(x) - p)`, and
  `exp(-Abs(x - y))` raised `TypeError` or `AssertionError`.
- `integrate(exp(-1/x), (x, 0, 1))` and the same integral between other limits
  around or beside 0 raised `TypeError`.
- `integrate` grows its stack where it integrates parts of an integrand, and where
  it compares a long integrand with its rules, or puts long parts of it in order. It
  could crash, mostly in a thread with a small stack.
- `integrate` gives exponential integrals where the hyperbolic ones lose their digits
  to cancellation, such as in the answer for `(c*e + d*e*x)**3/(a + b*asinh(c + d*x))`.
- The antiderivative of `(a + b*x + c*x**2)**p` has values for `p = -2`, `-3`, and so
  on, and is real where the quadratic is positive and has no real zeros. This also
  holds for products with polynomials.
- `integrate` finds `sqrt(a + b*x**2 + c*x**4)/(d + e*x**2)**2`, also without `b`. It
  took the sign of a coefficient from a form that wasn't simplified, and its check
  rejected the answer.
- `integrate` finds `x**m/((d + e*x**2)*sqrt(a + c*x**4))` and
  `(a + c*x**4)**p/(d + e*x**2)**3`. It split a sum that a rule needs as it is.
- `integrate` finds more integrals with `appellf1` and elliptic functions, such as
  `(e + f*x)**p*(g + h*x)**q/((a + b*x)*(c + d*x))`,
  `(A + B*sin(x)**2)*(a + b*sin(x)**2)**p`, and
  `sqrt(a + c*x**2)/((d + e*x)*sqrt(f + g*x))`. It had the right answer, but its check
  couldn't evaluate it at enough points. Arguments of special functions no longer
  have fractions inside of fractions.
- `solve` and `reduce_inequalities` failed with `ValueError` for an absolute value
  and an irrational number, such as `Abs(x - 1) < sqrt(2)`.
- `simplify` of conditions failed with `TypeError` where a part has a pole, such as
  `(1/x < 2) & (x < 1)`.
- Polynomial steps that reach the work limit no longer print a Rust panic, as
  `integrate(1/((0.31 + exp(-1.1*x**2))*(x**2 + 0.9)), x)` did.

### Faster

- `dsolve` gives up much earlier on first-order equations without a symmetry that
  the method `lie_group` can find: one took 23 seconds, and 0.2 now. For some
  Riccati equations with parameters it had solved the same equation inside of
  itself, up to 100 times.
- `integrate` leaves the integration rules when a question that they ask takes too
  long to decide, and goes on with the other methods. Some integrals of nested
  exponentials took more than 5 seconds for that reason.
- Products of polynomials in several variables with few terms, as in some greatest
  common divisors with `I`.
- `expand` of large products of sums with functions takes about a fifth less work.
- `pdsolve` limits the work of SymPy's method and goes on with its own:
  `u_x + a*u_y = u + sin(b*x)` ran for minutes, and takes about 3 seconds now.
- **`groebner`** over the rational numbers and over `GF(p)`, for `p` below `2**64`,
  uses the F4 algorithm. Over the rational numbers it computes modulo several primes
  and then proves the result exactly, so a basis is never just probably right. The
  classical system cyclic-6 takes hundredths of a second there, and cyclic-7,
  katsura-9 and eco-10 a few seconds. Over `GF(p)` cyclic-6 takes 2 milliseconds
  instead of 3 seconds, and cyclic-7 a tenth of a second, where it had no answer
  after a minute. The bases are the same as before. Systems that take the earlier
  algorithm little work are left to it, and with the others the two take turns until
  the first has the basis. The earlier one is up to twice as fast as it was.
- A loop over `G.exprs[i]` or `G[i]` of a Groebner basis built the expressions of
  the whole basis at every step. They are built once now.

## 0.1.5 (2026-12-31)

### Wrong answers corrected

These are in every version from 0.1.0 to 0.1.4.

- **Second and higher derivatives** of a function that has a derivative among its
  arguments, such as `f(x**2 + 1, g(x**2 + 1).diff(x))`, contained a symbol that
  nobody had made, with a name such as `_x**2 + 1`, in place of the expression
  `x**2 + 1`. The series of `ff(x - 1, acsc(1/x))` was wrong in the same way.
- **`dsolve`** gave solutions that don't solve the equation:
  - `x*y'' - (2*x**2 + 1)*y' = 0` was taken for an Euler equation and gave
    `C1 + C2*x**(2*x**2 + 2)`. This happened where a coefficient has a second factor
    with `x`.
  - Some linear equations of the first order, such as `y' + 2*y*csc(2*x) = sin(x)`,
    and some that an integrating factor makes exact, such as
    `sin(2*x)*y' = 2*y + 2*cos(x)`, had a wrong particular solution.
  - Some long solutions with three roots of a cubic equation, such as those of
    `2*x + (4*x + y - 6)*y' - y = 0`, mixed two meanings of the constant `C1`.
  - Both constants of a solution with a `Piecewise` could be called `C1`, which loses
    solutions: so in `y'' = c*(y'**2 + 1)**(3/2)` with `hint="nth_order_reducible"`.
  - Power series, the answer for some linear equations of the second order, had wrong
    coefficients where the equation has parameters: `b*c*x**2/4` in place of
    `b*c*x**3/6` for `y'' = (a*x**2 + b*c*x)*y`. The answer could also be an empty
    `O(1)`. Series with more than 12 terms were wrong without parameters too,
    and so were those at a point `x0` other than zero, and some with coefficients
    such as `exp(x)`, for instance `y'' = exp(x)*y` with `n=3`. The remainder at `x0` is now written
    `O((x - x0)**n, (x, x0))`, and initial conditions at `x0` are met.
  - Some equations had false solutions beside the right ones, such as three of the
    four with `LambertW` for `(2*y - x)*y'/y**2 + (x*y + 1)/y = 0`. Bela now
    puts the solutions into the equation and leaves out those that prove false.
  - The hint `2nd_power_series_regular` ignored initial conditions that the series
    can't meet, such as those at another point, and gave a general solution. It
    refuses them now; without a hint, `dsolve` tries its other methods.

### New

- **`integrate_many`, `solve_many`, `simplify_many`, `limit_many`,
  `summation_many`, `dsolve_many`, `diff_many`, `expand_many`, `factor_many`, and
  `series_many`** in `sympy_bela` take a list of independent calls and return the
  results of the single calls in order. With **`set_num_threads`**, also new in
  `sympy_bela`, or the environment variable `BELA_THREADS` they can work on several
  of them at once. Limits at nonzero finite points stay
  on the calling thread. See [Independent
  calls](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/independent-calls.md).
- **`integrate`** looks for a substitution where its rules have no answer, for
  algebraic functions with one square root, cube root, or fourth root:
  `(3*x**5 + 2)/(sqrt(x**5 - 1)*(x**5 - x**2 - 1))` gives
  `log(x/sqrt(x**5 - 1) - 1) - log(x/sqrt(x**5 - 1) + 1)`. It stayed unevaluated
  before. Like those by the rules, these answers are checked, and
  special values of parameters get their own case.

### Fixed

- A number with an enormous exponent, such as `exp(exp(50.0))`, no longer
  crashes `Rem`, `divmod`, `evalf`, or the power of a matrix, and `solve` takes
  it. A remainder or `nsimplify` leaves it as it is; `int`, `floor`, and `round` give an
  `OverflowError` or a `MemoryError`. `int` of an extremely small number is 0.
- `dsolve` failed with an internal error for some equations of Clairaut, such as
  `(y - x*y')*(y' - 1) = y'`.
- `dsolve` and `classify_ode` failed with `IndexError` for some linear equations of
  the second order, such as `x**2*(4 - 2*x)*y'' - x*(4 - x)*y' + (3 - x)*y = 0`.
- `dsolve` refused initial conditions that leave two values for a constant, when
  both give the same solution.
- `integrate` could end the whole Python process with a stack overflow, when Ctrl-C or
  a limit on the work came in one step of the Risch algorithm. This is an old fault.
- `dsolve` failed with `TypeError` for some equations with floating-point numbers,
  such as `x**2*y'' + 2*x**2*y' + (x - 0.75)*y = 0`.
- Ctrl-C ends a long call within about a second in many places that didn't react
  to it, some for minutes: `fu`, `trigsimp`, `simplify`, `det`, `inv`,
  `resultant`, `gcd`, `collect`, and `expand` of a high power, and
  `integrate` with decimal numbers.
- `copy`, `deepcopy`, and `pickle` of an object of your own subclass of
  `FiniteSet`, `Interval`, or `Set` keep its class. They gave an object of the
  class of bela, or failed.
- Some derivatives, such as that of `besselj(g(x), x**2 + 1)`, had their terms or
  signs in a different order from one process to the next. `to_bytes` of a
  derivative is the same in every process too.
- The antiderivative of `(cosh(x) - sinh(x))/(cosh(x) + sinh(x))` always has the
  exponential form, whatever was integrated before.
- `integrate` recognizes a linear argument in any form, such as that of
  `asec((2*x - 3)*(p - 5))`, where it gave a very long answer or none.

### Faster

- `integrate` gives up earlier on some functions with decimal numbers: one took
  45 seconds, and 0.6 with fractions in their place.
- **`trigsimp`** and the functions that use its rules remember what a rule made
  of a large part, and don't work it out again where the part comes back.
- Counting the nodes of a large expression, which sorting expressions needs,
  had become slower in 0.1.4. It now takes less work than in 0.1.3.

## 0.1.4 (2026-12-30)

### Wrong answers corrected

- **`simplify`** could give a wrong result for a power of `1/sin` or `1/cos`
  whose argument has a power of the same function: `sin(sin(x)**4)**(-4)`
  could become `sin(sin(x)**(-4))**(-4)`. The same goes for `TR15` and `TR16` of
  `sympy.simplify.fu`. Affected versions: 0.1.0 to 0.1.3.

### New

- **`to_bytes` and `from_bytes`** turn expressions, matrices, polynomials, and
  Python containers of them into bytes and back. Every later version of bela can
  read them, and reading never runs code from them. See [Saving
  expressions](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/saving.md).
- **`jacobian` and `hessian`** take `bela={"minimize": "operations"}`: of two
  equal forms, they return the one that needs fewer operations after `cse`.

### Other corrections

- **`nargs`** of `legendre_symbol`, `jacobi_symbol`, `kronecker_symbol`,
  `divisor_sigma`, and `udivisor_sigma` said one argument. The first three take
  two, the others one or two.

### Faster

- **Expressions with many shared parts:** `default_sort_key`, `ordered`,
  `doit`, `refine`, `Poly`, `linsolve`, and `nsimplify` do the work for each
  distinct part once. Before, they did not finish on expressions that repeat a
  part in every one of 30 or more levels.
- **`limit`, `series`, `trigsimp`, `simplify`, and `solve`** repeat much less
  work in such expressions. In our example, 0.1.3 needed more than 5 seconds
  from 4 to 6 levels on. Now `series` takes 4 seconds for 10 levels, `limit`
  5 seconds for 12, and `trigsimp` 4 seconds for 20.
- `count_ops`, `count`, and `ordered` are faster on ordinary expressions, too.

### Changed

- The messages of errors in limits and series cut off an expression that is
  longer than 10,000 characters.

## 0.1.3 (2026-12-30)

### Wrong answers corrected

Affected versions: 0.1.0 to 0.1.2.

- **Inverse Laplace transforms with symbolic exponents** could be 0, as for
  `1/(s*s**b)`. Some functions got an inverse although they have none, such as
  `gamma(s)`. Now bela gives the right inverse, or leaves the transform
  unevaluated.
- **Laplace transforms of a `Piecewise`** with a symbolic bound could have a
  condition that never holds, or a wrong value if the bounds are in the other
  order.
- **Limits at `-oo`** in a variable declared negative could have the wrong sign:
  `limit(sqrt(x**2 + 1)/x, x, -oo)` was 1. It is -1.

In SageMath, affected version: 0.1.2.

- **Assumptions about a bound variable** changed integrals, sums, and limits
  over that variable. After `assume(x > 0)`, the integral of `sgn(x)` from -3
  to 3 was 6. It is 0.
- **Integrating over something that is not a variable** gave a wrong result. If
  `x` was 5, `integrate(x^2, x, 0, 1, algorithm="bela")` gave 25. It is an error
  now.
- **Rising factorials** of negative integers became 0 in `to_sage`, and so in
  sums and integrals that contain them.
- **Numeric values** of some correct results were wrong, because SageMath
  evaluates `dilog` and a few other functions differently beyond their branch
  points. Results that contain such a number are now written in a form with the
  right value.

### Hangs and crashes corrected

Affected versions: 0.1.0 to 0.1.2.

- **Large expressions with many repeated parts.** `lambdify`, `count_ops`,
  `count`, `find`, `rewrite`, and `evalf(subs=...)` could run practically
  forever, for example on the Jacobian of a long chain of rotations. They now
  visit each distinct part once.
- **Integrals whose integrand changes sign many times**, such as that of
  `Abs(sin(4*x))` from 0 to 7, ran forever and ignored Ctrl-C.
- `stieltjes` of a complex order failed with an internal error in `evalf`. It
  stays unevaluated.

### Added

- **SageMath.** `algorithm="bela"` works for `product`, `laplace`,
  `inverse_laplace`, and `simplify`, too.
- **SageMath.** `solve` accepts `domain="real"` for systems, and keeps the
  precision of coefficients with more than 53 bits.
- **SageMath.** Converted expressions work in SageMath's arithmetic, as in
  `2*to_bela(x)`.
- **SageMath.** Variables, limits, and endpoints can be objects of Bela, and
  `to_bela` returns such objects unchanged.

### Changed

- **SageMath.** Results that SageMath can't write come back unevaluated, not as
  a `ConversionError`.
- **SageMath.** Laplace transforms such as that of `(1 - cos(t))/t` are
  unevaluated as a whole, not a sum of transforms that don't exist.
- **SageMath.** Assumptions such as `a > 1` are used to choose between cases.
- **SageMath.** `enable()` returns nothing. `algorithm_libraries()` gives the
  table of libraries.
- **SageMath.** `solve` no longer adds to `assumptions()`.
- The guide's install command also works in SageMath 11.0 for Linux.

## 0.1.2 (2026-12-30)

### Added

- **SageMath.** The module `sympy_bela.sage` adds `algorithm="bela"` to
  `integrate`, `limit`, `sum`, and `solve`, and converts expressions with
  `to_bela` and `to_sage`. See [Using Bela in
  SageMath](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/sage.md).

## 0.1.1 (2026-12-30)

### Wrong answers corrected

Affected version: 0.1.0. The [release
notes](https://github.com/Sharom-Labs/Bela/releases/tag/python-0.1.1) have
examples.

- **Matrices** from sequences of other classes, which have `__len__` and
  `__getitem__` but not `__iter__`, had the wrong shape or only zeros. Lists,
  tuples, and NumPy arrays were not affected.
- **Matrices from mpmath 1.3** had all entries in one column.
- **Your own subclasses of `Set`:** sets of two different classes counted as
  equal if they had the same arguments.
- **Replacing a function** in a `ConditionSet`, `Subs`, or `Derivative` whose
  variable is an application such as `f(x)` could change the meaning
  ([#1](https://github.com/Sharom-Labs/Bela/issues/1)).
- **Image sets:** some intersections with half-lines were empty or too small,
  `is_disjoint` was wrong with them, and `contains` missed some elements.

### Added

- mpmath 1.4 is allowed.
- SageMath can use bela in place of SymPy.

### Changed

- Many calculations with functions that have no value, such as `gamma(zoo)`,
  give an answer or a clear error, not a `RecursionError`.
- Conditions without a symbol, such as `f(2) > 0`, work in a `Piecewise`.
- Integrals are faster.

## 0.1.0 (2026-12-28)

The first release, an alpha. The [release
notes](https://github.com/Sharom-Labs/Bela/releases/tag/python-0.1.0) say what
is better than in SymPy 1.14, and list the known issues.
