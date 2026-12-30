# Changes

What changed for users of bela, newest version first. Wrong answers come first
in each version, with the versions that have them: check there whether a result
that you already have is affected.

## 0.1.3 (not released yet)

### Wrong answers corrected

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
  points. Such results are now written in a form with the right value.

### Added

- **SageMath.** `algorithm="bela"` works for `product`, `laplace`,
  `inverse_laplace`, and `simplify`, too.
- **SageMath.** `solve` accepts `domain="real"` for systems, and keeps the
  precision of coefficients with more than 53 bits.
- **SageMath.** Converted expressions work in SageMath's arithmetic, as in
  `2*to_bela(x)`.

### Changed

- **SageMath.** Results that SageMath can't write come back unevaluated, not as
  a `ConversionError`.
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
