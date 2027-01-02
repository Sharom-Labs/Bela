# Empty interval difference membership orders a complex query

Pinned SymPy 1.14.0 constructs an order predicate for an empty set:

```python
from sympy import Complement, I, Interval, Symbol

r = Symbol('r', real=True)
c = Symbol('c', complex=True, finite=True)
s = Complement(Interval.open(2, r), Interval(-1, r))
p = s.contains(c)
assert s.subs(r, 5).contains(I) == False
p.subs(c, I)  # TypeError: Invalid comparison of non-real I
```

Every point of `(2, r)` belongs to `[-1, r]`, including when the former
interval is empty. Thus the difference is empty for every real `r`, and
membership is false even for nonreal finite queries. The returned predicate
is false on real queries but fails to represent membership on the full
stated domain. Replacing `2` with `3` exhibits the same defect. The seed-877
`contains` replay certified `false` on both sympy-Bela interfaces for both inputs.
The exact replay also refutes all three pinned-reference predicates at
`c=I`: they fail on a defined query. It records the result as undefined,
not as an incorrect returned Boolean.

Replay descriptor: `tests/py/sets/data/empty_interval_complex_membership_hunt4.json`.
