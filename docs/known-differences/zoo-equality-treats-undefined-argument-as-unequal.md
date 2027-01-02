# Equality with complex infinity is decided before specialization

In SymPy 1.14.0 an unknown expression can be declared unequal to
`zoo` before it has a value:

```python
from sympy import Ne, S, Symbol, false, zoo

x = Symbol('x')
k = Symbol('k', integer=True)
comparison = Ne(x - k, zoo)
witness = {x: zoo, k: S.One}
assert Ne(x - k, zoo, evaluate=False).xreplace(witness) is false
assert comparison.xreplace(witness) is false  # fails: returns true
```

Subtracting the finite integer leaves `zoo` unchanged. Its undefined
argument cannot serve as evidence of inequality with an expression
that could also become `zoo`. This also affects plain `Eq(x, zoo)`.
Both sympy-Bela interfaces now keep those comparisons undecided while still
rejecting equality when the other operand is known finite.

In historical `simplify` record `:298`, the premature unequality
removes a branch of an implication. At `x=zoo, z=0, k=p=1` the
original predicate is true and the resulting SymPy formula is false.
Replay seed: `tests/py/fuzz/document_seeds/zoo-argument-equality.json`.
