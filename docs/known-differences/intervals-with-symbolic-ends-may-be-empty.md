# Intervals with symbolic ends may be empty or a point

With real `r` and `s`, SymPy 1.14.0 decides these relations as if every
interval had more than one element:

| Relation | SymPy 1.14.0 | Values against it |
| --- | --- | --- |
| `Interval(0, r).is_subset(Interval(1, 5))` | False | `r = -1`: the empty set is a subset |
| `Eq(Interval(r, s), FiniteSet(1))` | False | `r = s = 1` |
| `Eq(Interval(0, r), Interval(s, 1))` | `Eq(0, s) & Eq(r, 1)` | `r = -1`, `s = 2`: both are empty |

sympy-Bela answers None, or keeps the equation, unless it can tell that the
interval has elements (or, against a finite set, a length). With `p`
positive, `Interval(0, p).is_subset(Interval(1, 5))` is still False.

Tests: `tests/py/core/assumptions/test_facts_against_values.py`.

The measure must respect the same condition: `Interval(0, r).measure`
is `Max(0, r)`, not `r`. In particular, `r = -1` makes the interval
empty, with measure zero rather than negative one.
