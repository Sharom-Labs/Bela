# Assumption facts are concluded from the converse of a rule

Several rules of SymPy 1.14.0 for `is_...` facts hold in one direction only,
but answer False when their condition is false. With `e` even, `p`
positive, `r` real, and `w` any complex number:

| Expression | SymPy 1.14.0 | A value against it |
| --- | --- | --- |
| `(e/3).is_integer`, so `S.Integers.contains(e/3)` | False | `e = 6` gives 2 |
| `Eq(Rational(3, 2)**p, 2)` | False | `p = log(2)/log(3/2)` |
| `Eq(I*r**Rational(1, 3), 0)` | False | `r = 0` |
| `((-1)**Rational(1, 4) - (-1)**Rational(3, 4)).is_irrational` | False | the difference is `sqrt(2)` |

`FiniteSet(e/3).intersect(S.Integers)` is then empty, and equations with
solutions become `False`.

In bela these facts are None unless a proof gives True or False. Its answer
is less definite there, and never contradicts a value that the assumptions
allow. A property test puts such values into every True and False fact of
about 8,000 expressions.

As in SymPy, `tan`, `cot`, `sec`, and `csc` of a real argument count as
extended real also at their poles.

Tests: `tests/py/core/assumptions/test_facts_against_values.py`.
