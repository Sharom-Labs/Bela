# Principal-branch conditions on `solveset` candidates

Verified on pinned SymPy 1.14.0. Both examples also affected sympy-Bela before
`solve-hunt-1`.

| Input | Domain | Pinned result | Correct solution set |
|---|---|---|---|
| `x**Rational(1,3) + 1` | real | `{-1}` | `EmptySet` |
| `x**Rational(2,3) - 1` | real | `{-1, 1}` | `{1}` |
| `log(x) + log(x+2)` | real or complex | `{-1-sqrt(2), -1+sqrt(2)}` | `{-1+sqrt(2)}` |
| `log(x-1) + log(x+1)` | real or complex | `{-sqrt(2), sqrt(2)}` | `{sqrt(2)}` |

To reproduce, import `Symbol, Rational, log, solveset, S` from `sympy`, set
`x = Symbol('x')`, and call `solveset(input, x, domain=S.Reals)` or
`domain=S.Complexes` as indicated.

**Powers.** The domain restricts the values of `x`; it does not convert
`Pow` into `real_root`. For negative `x`, the principal powers have arguments
`pi/3` and `2*pi/3`, respectively. Both have positive imaginary part, so neither
can equal the indicated real target. At `x = -1` the imaginary part is exactly
`sqrt(3)/2`. For nonnegative `x` the first equation has no solution and the
second has the unique solution 1. The complex counts are the same: away from
zero, the arguments of the two principal powers are restricted to sectors
excluding `-1`; in the second case, positive real output requires argument 0.

**Logarithms.** Let `z = x` for the first case and `z = x-1` for the second.
Exponentiating the original equality gives the necessary condition
`z*(z+2) = 1`, hence `z = -1 ± sqrt(2)`, even over the complex domain. At
`z = -1 + sqrt(2)` both arguments are positive and their product is 1, so the
logarithms sum to 0. At the other point both arguments are negative; the real
parts of the logs sum to 0, but the imaginary parts sum to `2*pi`. The log
product rewrite lost this branch information. Neither point is a pole.

Bela now rejects a finite branch-sensitive candidate if substituting it into
the original expression proves that the residual is not real (and therefore
not zero). An undecidable residual is not grounds for rejection. This covers
both domains without rejecting valid complex solutions on sight.

The seed-1843 hard replay reproduces this on transformed inputs, not just
those four expressions. For example, on SymPy 1.14.0,
`solveset(log(x+5) + log(x+9), x, domain=S.Complexes)` returns
`{-7 - sqrt(5), -7 + sqrt(5)}`. The first point makes both arguments
negative, hence the imaginary residual is exactly `2*pi`; only the second
point satisfies the equation. The calibration build returned `{-7 + sqrt(5)}` before the later compatibility restriction below. More generally,
for distinct real offsets `c,d`, the candidates of
`(x+c)*(x+d)=1` lie outside the two zeros of the factors, one on each
side. Only the upper candidate makes both arguments positive.

The shifted witness `log(x-2)+log(x)` has pinned candidates
`1±sqrt(2)` in both domains; direct substitution at `1-sqrt(2)` gives
imaginary residual `2*pi`. It is the `shift=2` regression alongside the
first two logarithmic rows.

Pinned `test_logarithmic` likewise expects `{-sqrt(10), sqrt(10)}` for
`log(x-3)+log(x+3)` on the reals. Exponentiation requires `x**2-9=1`.
At `sqrt(10)` both factors are positive and their product is 1, so the
original sum is zero. At `-sqrt(10)` both factors are negative and the
principal logs contribute `2*pi*I`. The adopted assertion keeps the
original equation and requires exactly `{sqrt(10)}`.

The hunt replay also checks integer translations and spacings of the
unit-slope affine log pair. For example, at the smaller candidate for
`log(x-5) + log(x-3)`, both arguments are negative and the imaginary
residual is exactly `2*pi`. Applying the branch test only at the three
original shifts let these translated wrong answers return after merging main.

The same check applies to translated cube-root and two-thirds powers
with integer targets. In the replay, `(x+7)**(2/3) - 4` produced `-15`
as a spurious candidate: its principal-power residual is
`4*(-1)**(2/3) - 4`, not zero. Its sole real solution is `1`.

## Identities and other branches

When the logarithms combine to an identity there are no candidates to check.
SymPy 1.14.0 returns the whole domain or nothing:

```python
from sympy import S, log, solve, solveset, symbols
x, y = symbols('x y')
solveset(log(x**2) - 2*log(x), x, S.Reals)     # Reals; at -1 it is -2*I*pi
solveset(log(x) + log(y) - log(x*y), x)        # EmptySet; 0 for positive x, y
solve(log(x**2) - 2*log(x), x)                 # []; every x > 0 is a root
```

Bela returns the equation as a `ConditionSet`, and `solve` raises
`NotImplementedError`. The pinned `test_logarithmic` and
`test_solve_logarithm` expect `Reals` for `log(x**y) - y*log(x)`; at `y = 2`
and `x = -1` the left side is `-2*I*pi`.

Candidates that depend on parameters keep the equation as their condition. In
`test_logarithmic`, `z - log(x) + log(y/(x*(-1 + y**2/x**2)))` has the roots
`±sqrt(y**2 - y*exp(z))` for real `z`, but for `z = 2*I*pi` they leave
`2*I*pi`.

A sum of logarithms can also reach targets outside the principal strip:
`log(x) + log(x - 1) = log(6) + 2*I*pi` holds at `x = -2`.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_combined_logarithms_keep_exactly_the_roots`.
