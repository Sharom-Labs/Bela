# Changes

What changed for users of bela, newest version first. Wrong answers come first
in each version, with the versions that have them: check there whether a result
that you already have is affected.

## 0.1.5 (not released yet)

### New

- **`integrate_many`, `solve_many`, `simplify_many`, `limit_many`,
  `summation_many`, `dsolve_many`, `diff_many`, `expand_many`, `factor_many`, and
  `series_many`** in `sympy_bela` take a list of independent calls and return the
  results of the single calls in order. With `set_num_threads` or `BELA_THREADS`
  they can work on several of them at once. Limits at nonzero finite points stay
  on the calling thread. See [Independent
  calls](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/independent-calls.md).
- **`integrate`** looks for a substitution where its rules have no answer, for
  algebraic functions with one square root, cube root, or fourth root:
  `(3*x**5 + 2)/(sqrt(x**5 - 1)*(x**5 - x**2 - 1))` gives
  `log(x/sqrt(x**5 - 1) - 1) - log(x/sqrt(x**5 - 1) + 1)`. It stayed unevaluated
  before. Like those by the rules, these answers are checked, and
  special values of parameters get their own case.
- **`integrate`** changes the variable for roots inside roots, until at most one
  root is left: `sqrt(1 + sqrt(x + 1))`, `sqrt(x + sqrt(x**2 + 1))/x`, and
  `x**2*(c*x**2 + d*sqrt(a + c**2*x**4/d**2))**p` have an answer now.
- **`integrate`** uses the signs of symbols that are declared positive or
  negative. For positive `a` and `b`, `1/sqrt(a - b*x**2)` gives
  `asin(sqrt(b)*x/sqrt(a))/sqrt(b)`, and answers with elliptic integrals often
  lose a factor. With other symbols the answers stay the same.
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

- **`integrate`** has rules for more integrals with symbolic powers:
  `(A + B*cos(x) + C*sin(x))*(a + b*cos(x) + c*sin(x))**n`,
  `sin(x)**m/(a*cos(x) + b*sin(x))`, the same with `cos(x)**m`, and
  `(g*cos(x))**p*(a + b*sin(x))**m*(c + d*sin(x))`; and for `atan(c*x)` or
  `atanh(c*x)` times `log(f + g*x**2)/x`. These rules have no proof yet; like all
  others, their answers are checked.

### Fixed

- `N` of an elliptic integral has digits in more cases where the amplitude is
  exactly on a branch cut, such as in antiderivatives with square roots. It gave
  `0.e+0`, which says that no digit is known. `integrate` finds more answers with
  elliptic integrals for the same reason.
- Ctrl-C ends a long call within about a second in many places that didn't react
  to it, some for minutes: `fu`, `trigsimp`, `simplify`, `det`, `inv`,
  `resultant`, `gcd`, `collect`, and `expand` of a high power.
- `copy`, `deepcopy`, and `pickle` of an object of your own subclass of
  `FiniteSet`, `Interval`, or `Set` keep its class. They gave an object of the
  class of bela, or failed.
- Some derivatives, such as that of `besselj(g(x), x**2 + 1)`, had their terms or
  signs in a different order from one process to the next.
- The antiderivative of `(cosh(x) - sinh(x))/(cosh(x) + sinh(x))` always has the
  exponential form, whatever was integrated before.
- `integrate` recognizes a linear argument in any form, such as that of
  `asec((2*x - 3)*(p - 5))`, where it gave a very long answer or none.
- `integrate` grows its stack where it integrates parts of an integrand, and where
  it compares a long integrand with its rules. It could crash in a thread with a
  small stack.
- `integrate` checks the answers of its rules at more points: on branch cuts and on
  both sides of them, between all singular points, and for parameters of any order
  of size. `sqrt(a + b/x)` had an answer that was wrong for negative `x`; now it
  gives `x*sqrt(a + b/x) + b*atanh(sqrt(a + b/x)/sqrt(a))/sqrt(a)`.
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

### Faster

- `integrate` gives up earlier on some functions with decimal numbers: one took
  45 seconds, and 0.6 with fractions in their place.
- `integrate` leaves the integration rules when a question that they ask takes too
  long to decide, and goes on with the other methods. Some integrals of nested
  exponentials took more than 5 seconds for that reason.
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
