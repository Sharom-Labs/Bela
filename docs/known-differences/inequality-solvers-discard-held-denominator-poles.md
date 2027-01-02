# Inequality solvers can return points where a held quotient is undefined

The source must be held, not `cancel`ed by the caller:

```python
from sympy import (Gt, Mul, Pow, S, Symbol, reduce_inequalities,
                   solve_univariate_inequality, solveset)
x = Symbol('x', real=True)
f = Mul((x-2)*(x-3)**2, Pow(x-2, -1, evaluate=False), evaluate=False)
r = Gt(f, 0, evaluate=False)
```

SymPy 1.14.0's `reduce_inequalities(r, x)` and
`solveset(r, x, domain=S.Reals)` can accept `2`. Replacing the numerator
with `x-2` also exposes the constant fast path of
`solve_univariate_inequality(r, x, relational=False)`, which returns Reals.
The independently certified nonconstant result is Reals minus `{2, 3}`;
for the constant quotient it is Reals minus `{2}`. The denominator
vanishes at `2`; cancellation only establishes the value on its complement.
The root at `3` is defined but fails the strict inequality. The exact
certificate isolates both boundaries and checks the open cells too.

sympy-Bela retains the guards of strict rational arithmetic when normalizing
inequalities, including at the constant fast path and the assumption recast.
The guard collection does not hoist poles from conditional expressions.
