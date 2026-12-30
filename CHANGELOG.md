# Changes

What changed for users of bela, newest version first. Wrong answers come first
in each version, with the versions that have them: check there whether a result
that you already have is affected.

## 0.1.3 (not released yet)

### Wrong answers corrected

- **SageMath.** `to_sage` turned a rising factorial of a negative integer, such
  as `RisingFactorial(-2, n)`, into 0. Results of `algorithm="bela"` that
  contain one could be wrong. Affected version: 0.1.2.

### Added

- **SageMath.** `algorithm="bela"` works for `product`, `laplace`,
  `inverse_laplace`, and `simplify`, too.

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
