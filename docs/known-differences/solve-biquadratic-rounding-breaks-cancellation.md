# Biquadratic root candidates after floating-point rounding

SymPy 1.14.0 returns symbolic formulas that cease to approximate the
roots of a biquadratic after an allowed parameter specialization:

```python
from sympy import Float, I, Symbol, solve, tan

x = Symbol('x')
k = Symbol('k', integer=True)
f = x**4 + k*x**2 + tan(1) + I*Float('1e-20')
roots = solve(f, x)
values = [root.evalf(75, subs={k: 10**20}) for root in roots]
assert any(1 < abs(value) < 100 for value in values)  # about 42.68
```

Arb encloses two returned candidates strictly between moduli 1 and 100.
At that scale `|k*x**2| > 10**20`, `|x**4| < 10**8`, and the constant
term has modulus less than 3. The reverse triangle inequality rules
out a root. Evaluating the already-rounded expressions at higher
precision cannot repair the cancellation. Replacing `tan(1)` with
`tan(-1)` gives the same failure (historical record `:766`).

Both sympy-Bela interfaces instead preserve the shared dyadic slope in the
quadratic discriminant. Their four expressions reconstruct a polynomial
with relative coefficient errors below `2**(-45)`; this is a backward
error certificate, not a uniform bound on individual root errors.

Replay seed: `tests/py/fuzz/document_seeds/solve-biquadratic-cancellation.json`.
