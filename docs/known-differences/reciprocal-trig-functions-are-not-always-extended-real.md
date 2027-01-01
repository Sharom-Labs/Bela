# Trigonometric functions with poles are not always extended real

For a finite real argument `r`, `tan(r)` and `sec(r)` can have a pole where
`cos(r)` is zero. `cot(r)` and `csc(r)` can have a pole where `sin(r)` is
zero. The value `zoo` at such a point is not on the extended real line.

```python
from sympy import Symbol, csc, pi, tan

r = Symbol("r", real=True)
assert tan(r).is_extended_real is None
assert csc(r).is_extended_real is None
assert tan(r).subs(r, pi/2).is_extended_real is False
```

SymPy 1.14 reports `True` for the symbolic real argument even though the
pole is allowed by its assumptions. bela leaves the property undecided
until it can exclude the pole or establish that the value is nonreal.
