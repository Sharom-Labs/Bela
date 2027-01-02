# Assumption facts are concluded from the converse of a rule

Several rules of SymPy 1.14.0 for `is_...` facts hold in one direction only,
but answer False when their condition is false. With `e` even, `p`
positive, `r` real, and `w` any complex number:

| Expression | SymPy 1.14.0 | A value against it |
| --- | --- | --- |
| `(e/3).is_integer`, so `S.Integers.contains(e/3)` | False | `e = 6` gives 2 |
| `Eq(Rational(3, 2)**p, 2)` | False | `p = log(2)/log(3/2)` |
| `Eq(I*r**Rational(1, 3), 0)` | False | `r = 0` |
| `(k/o).is_integer` with `k` even, `o` an odd prime | False | `6/3` |
| `asin(q).is_rational` with `q` rational | False | `asin(0)` is 0 |
| `re(t).is_algebraic` with `t` transcendental | False | `re(1 + I*pi)` is 1 |
| `Mod(w, 3).is_nonnegative` | True | `Mod(I, 3)` is `I - 3*floor(I/3)`, which is `I` |
| `((-1)**Rational(1, 4) - (-1)**Rational(3, 4)).is_irrational` | False | the difference is `sqrt(2)` |

`FiniteSet(e/3).intersect(S.Integers)` is then empty, and equations with
solutions become `False`.

In sympy-Bela these facts are None unless a proof gives True or False. Its answer
is less definite there, and never contradicts a value that the assumptions
allow. A property test puts such values into every True and False fact of
about 8,000 expressions.

As in SymPy, `tan`, `cot`, `sec`, and `csc` of a real argument count as
extended real also at their poles.

Tests: `tests/py/core/assumptions/test_facts_against_values.py`.

The factorial family has the same problem in its guarded tests. Knowing
that `u` is not an integer does not make `factorial(u)` real: `u = I`
gives `Gamma(1 + I)`, approximately `0.4980 - 0.1549*I`. A lower argument
that is not an integer doesn't exclude an integer binomial value:
`binomial(1/2, 1/2) = 1`. An integer plus `pi` doesn't force a noninteger
rising factorial either: `rf(-1, pi) = 0` since the denominator
`Gamma(-1)` has a pole and the numerator `Gamma(pi - 1)` is finite.

For falling factorials, `ff(pi, m).is_integer` cannot be false for a
nonnegative integer `m`: at `m = 0` the empty product is `1`. Nor is
noninteger order alone a proof of a noninteger value, even with an integer
base. On `(-4, -7/2]`, `Gamma(t)` tends to `+oo` at the left end and is
`16*sqrt(pi)/105 < 1` at the right end. Thus some `t` strictly between
those endpoints has `Gamma(t) = 1`. Then `ff(0, 1 - t) = 1/Gamma(t) = 1`
with noninteger order. This disproves the inference used by the guarded
assertions, not specifically the claim for orders `k + pi` with integer
`k`; Bela has no proof for that narrower family either.

An unknown lower argument also does not turn `binomial(-1, x)` into a
pole. At `x = 1`, its value is `-1`. An unevaluated integral of
`besselk(0, x*binomial(-1, x))` therefore retains that factor instead of
replacing it with `zoo`.
