# `rsolve` returns zero despite nonzero initial data

Pinned observation: SymPy 1.14.0 returns `0` for this initial-value problem:

```python
from sympy import Function, Symbol, rsolve

n = Symbol("n", integer=True)
f = Function("f")
rsolve(f(n+2) - 2*n*f(n+1) + f(n), f(n), {f(0): 1, f(1): 0})
```

The leading coefficient is one, so the recurrence determines the sequence
uniquely from the two initial data. Forward substitution gives
`1, 0, -1, -2, -7, ...`. In particular, the returned expression gives `0`
at index zero instead of `1`.

sympy-Bela returns `None` for this input: the hypergeometric search does not
find a closed form satisfying the conditions. A zero solution of the
homogeneous equation alone cannot stand in for a solution of the
initial-value problem.
