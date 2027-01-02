# `solveset` inverts inverse functions without their principal range

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import I, S, Symbol, acos, acosh, asin, log, pi, solveset
x = Symbol('x')
print(solveset(asin(x) - 2, x, S.Reals))   # {sin(2)}, not EmptySet
print(solveset(acos(x) + 1, x, S.Reals))   # {cos(1)}, not EmptySet
print(solveset(acosh(x) + 1, x, S.Reals))  # {cosh(1)}, not EmptySet
print(solveset(log(x) - 2*pi*I, x))        # {1}, not EmptySet
```

`F(u) = v` for an inverse function `F` is inverted to `u = F^-1(v)`, which
is right only when `v` lies in the range of `F`. On real arguments `asin`
takes values in `[-pi/2, pi/2]`, `acos` in `[0, pi]` and `acosh` in
`[0, oo)`, so the targets 2, -1 and -1 are never reached: `asin(sin(2)) =
pi - 2`, `acos(cos(1)) = 1` and `acosh(cosh(1)) = 1`. The real values these
functions take on complex arguments are the same intervals, so the
complex domain has no solution either. The principal logarithm has
imaginary part in `(-pi, pi]`; `log(1) = 0`, not `2*pi*I`, and `log(x) =
-I*pi` likewise has no solution. The same holds for `atan`, `acot`, `asec`,
`acsc`, `asech`, `acoth`, `acsch` (real ranges) and `asinh`, `atanh`
(imaginary part in `[-pi/2, pi/2]`).

sympy-Bela drops targets that provably lie outside the range. A symbolic
target of a function with a restricted real range is kept under the
condition `Contains(target, range)` (a `ConditionSet`); see
[the complex logarithm page](solveset-complex-log-ignores-the-principal-strip.md)
for symbolic logarithm targets.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_real_inverse_function_roots_lie_in_its_range`
and `::test_target_outside_principal_range_has_no_root`.

## Symbolic targets

`solveset(asin(x) - a, x)` gives `{sin(a)}` and `solveset(sqrt(x) - a, x)`
gives `{a**2}` without a condition. At `a = 2` the first is `{sin(2)}`, but
`asin(sin(2)) = pi - 2`; at `a = -1` the second is `{1}`, but `sqrt(1) = 1`.
Bela keeps the condition: `Eq(asin(sin(a)), a)` for a complex target, the
range for a real one, or the equation itself when no simpler form is known.

`solve` returns a list, which can't carry a condition. It answers for generic
parameters, as SymPy does: `solve(sqrt(x) - a, x)` is `[a**2]`. It gives no
answer where the assumptions or the numbers settle that there is none, as for
`asin(x) - 2`; see
[the page on principal powers](solve-principal-powers-lose-inverse-conditions.md).

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_parametric_inverse_agrees_with_the_number`.
