# `solve` misses the root of two parallel `Min` branches

Pinned SymPy 1.14.0 returns `[]` for each of these equations:

```python
from sympy import Min, solve, symbols, tan

x, y, z = symbols('x y z')
print(solve(Min(x + y, x), x))
print(solve(Min(x + y, x) + 1, x))
print(solve(Min(x + y, x) + tan(z), x))
```

At `y = -1`, the minimum is `x - 1` on the real line. Hence `x = 1`
is a root of the first equation, and `x = 0` is a root of the second.
Choosing `z = 0` gives the same exact root `x = 1` for the tangent
variant. On the regular real domain the unique root is obtained by
selecting the lower branch according to the sign of `y`.

Both sympy-Bela interfaces return conditional candidates. Exact branch
selection certifies those outputs for the two constant-offset equations,
including the seam at `y=0`. The seed-877 replay also verifies the
tangent variant (`findings-500aa6a54.jsonl:486`) on the regular real
domain: away from its poles, `tan(z)` is a finite real shift in the
same two slope-one branches.
