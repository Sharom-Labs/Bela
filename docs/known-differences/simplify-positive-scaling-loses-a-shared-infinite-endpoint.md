# Simplifying a scaled inequality loses a shared infinite endpoint

Pinned SymPy 1.14.0 simplifies `3*x <= x` to `x <= 0` even for an
explicitly extended-real symbol:

```python
from sympy import Le, Symbol, oo, simplify

x = Symbol('x', extended_real=True)
f = Le(3*x, x)
assert f.subs(x, oo) == True
assert simplify(Le(3*Symbol("x", extended_real=True), Symbol("x", extended_real=True))).subs(x, oo) == False
```

At positive infinity, both sides of the original inequality are positive
infinity. Both sides also agree at negative infinity. Subtraction to
isolate `x` is valid only at finite points and loses the positive endpoint.

The seed-877 historical descriptor `:1665` combines this inequality with
`Ne(Float(0.1) + k + y, oo**3)` for integer `k`; the mutant uses `oo**5`.
At `x=oo, k=y=0` the second predicate is true in both, so the complete
answer must be true. Both sympy-Bela interfaces formerly lost this endpoint as
well. They now retain the original scaled comparison when the variable
can be infinite. The regression also checks `And(3*x <= x, x > 0)`.
