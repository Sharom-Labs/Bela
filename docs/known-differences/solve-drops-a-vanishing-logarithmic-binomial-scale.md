# `solve` drops roots when a logarithmic binomial scale vanishes

SymPy 1.14.0 returns a finite list for a polynomial multiplied by a
parameter-dependent scale. That list misses an entire parameter fiber:

```python
from sympy import Float, S, Symbol, exp, log, solve

x = Symbol('x')
z = Symbol('z')
r = Symbol('r', real=True)
k = Symbol('k', integer=True)
f = (k + log(r) + Float('0.5', 30)) * (x**4 + z*x)
roots = solve(f, x)
assert all(root.subs(z, 0).is_zero for root in roots)
assert f.subs({k: 0, r: exp(-S.Half), z: 0, x: 1}) == 0
```

The specialization is admissible: the logarithm of the positive real
`exp(-1/2)` is `-1/2`, so the scale vanishes identically in `x`.
In fact every finite complex `x` is a root on this fiber. Dividing by
`r**Float('4e10')` preserves the counterexample because this power is
nonzero and finite at the witness. The same argument applies to the
quintic mutation from historical record `:374` (replay seed 883).
The checker does not rely on numerical evaluation of the large power.
The full historical shape is seeded in
`tests/py/fuzz/document_seeds/solve-log-binomial-scale.json`.

Both sympy-Bela interfaces now decline the finite-list `solve` request for
these shapes. Specialize the parameters first and use `solveset` to
represent the full complex plane. The regression also covers the
quadratic mutation of the document seed.
