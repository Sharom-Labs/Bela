# `solve` drops the active branch condition for `Max`

Pinned SymPy 1.14.0 returns `[-1/sqrt(y)]` for:

```python
from sympy import Max, Rational, solve, sqrt, symbols

x, y = symbols('x y')
f = 1/sqrt(y) + Max(-Rational(5, 6), x)
roots = solve(f, x)
print(roots)
print(f.subs(y, 1).subs(x, roots[0].subs(y, 1)))  # 1/6, not zero
```

At the allowed specialization `y = 1`, the proposed root is `-1`.
Since `-1 < -5/6`, the maximum is `-5/6`, and the residual is exactly
`1 - 5/6 = 1/6`. At this specialization there is no real root: the maximum
is bounded below by `-5/6`. The proposed branch `x = -1/sqrt(y)` can only
solve the equation when its `Max` branch is active, so a bare expression
without a condition is not a valid solution claim for all allowed inputs.

The same counterexample works with `sqrt(y)` instead of `1/sqrt(y)`.
These are original and mutated inputs from historical record 100, replayed
with seed 877 on both sympy-Bela interfaces and black-box SymPy. Bela retained
a conditional expression; this witness refutes the unconditional reference
answer, not certifies completeness of the native result.

A second witness detects incompleteness in the previously guarded Bela
result. Write `a = Rational(5, 6)`. At `y = a**2` for `sqrt(y)`, or
`y = a**-2` for `1/sqrt(y)`, the equation becomes `Max(-a, x) - (-a) = 0`.
Its real solution set is `Interval(-oo, -a)`, including the endpoint.
The old strict guard returned no root there; even a non-strict guard
would give only the endpoint. Specializing the parameter before calling
`solveset` preserves the full interval. The Bela `solve` fix
explicitly declines this non-isolated family rather than returning a list.
