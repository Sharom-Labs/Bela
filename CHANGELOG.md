# Changes

What changed for users of bela, newest version first. Wrong answers come first
in each version, with the versions that have them: check there whether a result
that you already have is affected.

## 0.1.6 (not released yet)

### Wrong answers corrected

These are in 0.1.4 and 0.1.5, and most of them in SymPy too.

- **`solve`** gave false solutions of systems with a root, a logarithm, or an inverse
  function that become linear without it: `solve([sqrt(x + y) + 2, x - y], [x, y])`
  gave `{x: 2, y: 2}`, and gives `[]` now. With a condition made of several, such as
  `solve([x**2 - 4, (x > 1) | (x < -3)], x)`, it found nothing. `reduce_inequalities`
  of a single `Or` or `And` was `False`.
- **`simplify`** of conditions lost those that hold at a single point:
  `(r**2 <= 0) & (r < 1)` gave `False`, and gives `Eq(r, 0)` now. A `Piecewise`
  with such a condition lost its value at that point.
- **`simplify`, `powsimp`, and `powdenest`** lost a factor of a power:
  `(x**2*exp(sqrt(2)))**y` gave `2**(y/2)`.
- **`solveset`** over the real numbers lost solutions with an absolute value inside
  another: `Abs(Abs(x) - 1) - 5` had none, and has `{-6, 6}`.
- **`factor`, `factor_nc`, `separatevars`, and `combsimp`** lost terms with
  noncommutative symbols: `A*B - B*A + 1/A` gave `1/A`.
- **`cse`** gave commutative symbols to noncommutative parts, so that putting them
  back changed the order of the factors.

### New

- **`lambdify(args, expr, modules="bela")`** makes a function that runs on Bela's
  own evaluator, without generated Python code. Calls with single numbers of a long
  expression are several times faster than with `cse=True`. It takes every function
  that `N` can evaluate, and `Piecewise`, and elliptic integrals have the right value
  on a branch cut too. Where it can't do something, it gives a `LambdifyFallbackWarning` and
  the ordinary function. See [Fast numeric
  functions](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/numeric-functions.md).

- **`simplify(expr, bela={"effort": "max"})`** returns the shortest form that all
  simplifying functions find together, on the whole expression and on its parts.
  For example, `(2*x + 3)/(x**2 + 3*x + 2)` gives `1/(x + 2) + 1/(x + 1)`. It is never
  longer than the result of plain `simplify`, and takes longer to find.
  `{"full_simplify": True}` now means the same. See [Differences from
  SymPy](https://github.com/Sharom-Labs/Bela/blob/main/docs/differences-from-sympy.md).

### Changed

- **`simplify` tries more**: it also factors polynomials, also inside of roots and
  other functions, rationalizes and denests numbers, and recognizes numbers that
  are exactly zero. For example, `sqrt(a**2 + 2*a*b + b**2)` gives `a + b` for
  positive symbols, and `1/(sqrt(2) + sqrt(3))` gives `sqrt(3) - sqrt(2)`. The
  result is never longer than before by the measure in use. Code that compares the
  result with an expanded form, as `simplify(e) == x**2 + 2*x + 1`, can need a
  change.

### Fixed

- `solve` and `reduce_inequalities` failed with `ValueError` for an absolute value
  and an irrational number, such as `Abs(x - 1) < sqrt(2)`.
- `simplify` of conditions failed with `TypeError` where a part has a pole, such as
  `(1/x < 2) & (x < 1)`.
- Polynomial steps that reach the work limit no longer print a Rust panic, as
  `integrate(1/((0.31 + exp(-1.1*x**2))*(x**2 + 0.9)), x)` did.

## 0.1.5 (not released yet)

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
