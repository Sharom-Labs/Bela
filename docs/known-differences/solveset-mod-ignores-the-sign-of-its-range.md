# Modular `solveset` ignores the sign range of `Mod`

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Mod, S, Symbol, solveset
x = Symbol('x')
print(solveset(Mod(x, 3) + 1, x, S.Integers))    # ImageSet(3*n - 1), not EmptySet
print(solveset(Mod(x, -3) - 1, x, S.Integers))   # ImageSet(1 - 3*n), not EmptySet
```

`Mod(a, m)` takes the sign of the divisor: it lies in `[0, m)` for `m > 0`
and in `(m, 0]` for `m < 0`. So `Mod(x, 3) = -1` and `Mod(x, -3) = 1` have
no solution; for example `Mod(2, 3) = 2`, not `-1`. `invert_modular` only
rejects targets with `|rhs| >= |m|`.

sympy-Bela also returns `EmptySet` when the target and the modulus have
opposite strict signs.

Regression: `tests/py/solvers/solveset/test_solveset_modular.py::test_mod_solution_set_matches_brute_force`.
