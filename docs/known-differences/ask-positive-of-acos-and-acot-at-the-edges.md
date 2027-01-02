# Positivity of `acot` and `acos` at boundary values

Pinned SymPy 1.14.0 reports both values positive:

```python
from sympy import Q, Symbol, acos, acot, ask

x = Symbol("x")
assert ask(Q.positive(acot(x)), Q.real(x)) is True
assert ask(
    Q.positive(acos(x)), Q.nonnegative(x + 1) & Q.nonpositive(x - 1)
) is True
```

SymPy's `acot` has the range `(-pi/2, pi/2]`: `acot(-1)` is `-pi/4`, so a real
argument doesn't decide the sign. The facts in the second query allow
`x = 1`, and `acos(1)` is `0`, which is not positive.

sympy-Bela answers `None` to both. It proves `Q.positive(acot(x))` from
`Q.nonnegative(x)` and `Q.positive(acos(x))` from `Q.negative(x - 1)` with
`Q.nonnegative(x + 1)`.
