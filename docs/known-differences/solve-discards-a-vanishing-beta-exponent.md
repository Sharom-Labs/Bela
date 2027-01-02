# Solve discards a beta exponent that can vanish

SymPy 1.14.0 returns base roots for a power without checking its exponent:

```python
from sympy import Rational, Symbol, beta, solve

x, y = Symbol('x'), Symbol('y')
w = Symbol('w', nonzero=True)
f = (x**3 + 2*y)**(beta(x, w)**Rational(1, 3))
a = -Rational(1, 2)
roots = solve(f, x)
assert any(r.subs(y, Rational(1, 16)).expand(complex=True) == a for r in roots)
assert f.xreplace({x: a, y: Rational(1, 16), w: a}) == 1
```

At this parameter value both numerator Gamma factors are finite but
Gamma(-1) in the denominator has a pole, so the beta function has a
zero. The proposed root makes the base zero as well and the resulting
power is `0**0 = 1`, not zero. Historical record `:1603` and its degree-four
mutation both exhibit the defect. The pre-fix sympy-Bela outputs also propose
this invalid root. `solveset` can retain the original equation as a
membership predicate instead of returning unconditional base roots.

Replay seed: `tests/py/fuzz/document_seeds/solve-beta-exponent-zero.json`.
