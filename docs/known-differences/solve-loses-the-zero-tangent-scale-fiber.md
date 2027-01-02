# Solve loses the zero tangent scale fiber

SymPy 1.14.0 returns three symbolic candidates for this equation:

```python
from sympy import S, Symbol, solve, solveset, tan

x = Symbol('x')
k = Symbol('k', integer=True)
r = Symbol('r', real=True)
m = Symbol('m', integer=True, nonnegative=True)
f = tan((x**3 + k)*(k + m/r))
assert len(solve(f, x)) == 3
assert solveset(f.xreplace({k: -1, r: 1, m: 1}), x) == S.Complexes
```

The scale vanishes at this specialization without introducing a pole.
Every finite complex number solves the specialized equation, which no
finite list of point expressions can represent. The returned candidates
also have a vanishing denominator at that specialization. Historical
record `:593` reproduces this defect on the pinned reference and both
pre-fix sympy-Bela interfaces.

Replay seed: `tests/py/fuzz/document_seeds/solve-tangent-scale-zero.json`.

The degree-four mutation has the same full-plane fiber at the same
parameter point; SymPy 1.14 returns four candidates for it.

Both fixed Bela interfaces explicitly decline the finite-list request
for the cubic and quartic inputs. The regression verifies that
specializing first and calling `solveset` returns `Complexes`.
