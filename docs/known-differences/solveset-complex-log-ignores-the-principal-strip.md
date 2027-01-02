# `solveset` and `invert_complex` drop the principal-strip condition of `log`

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Symbol, log, solveset
from sympy.solvers.solveset import invert_complex
x, a = Symbol('x'), Symbol('a')
print(solveset(log(x) - a, x))         # {exp(a)}, unconditionally
print(invert_complex(log(x), a, x))    # (x, {exp(a)})
```

The principal logarithm satisfies `-pi < im(log(z)) <= pi`. So `log(x) = a`
has the solution `exp(a)` exactly when `-pi < im(a) <= pi` and no solution
otherwise: at `a = 2*pi*I` the claimed root is `exp(2*pi*I) = 1`, and
`log(1) = 0`. An unconditional `{exp(a)}` is wrong for every `a` outside
the strip.

sympy-Bela returns `ConditionSet(x, Contains(im(a), Interval.Lopen(-pi, pi)),
{exp(a)})` (the condition may print in relational form). Numeric targets
are decided directly.

Adopted pinned assertion: `solvers/tests/test_solveset.py::test_invert_complex`
asserted `invert_complex(log(x), y, x) == (x, FiniteSet(exp(y)))`. The
adopted form keeps the input and checks both sides of the strip:
substituting `y = 1` gives `{E}` and `y = 2*pi*I` gives `EmptySet`
(`just/reference/sympy_adoptions.py`).

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_symbolic_complex_log_target_keeps_principal_strip_condition`.
