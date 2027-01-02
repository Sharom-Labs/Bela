# `solve` drops a zero-scale fiber in polygamma products

SymPy 1.14.0 returns a finite list that leaves out an admissible parameter
specialization in this replay (history record `:394`, replay seed 883):

```python
from sympy import Float, Rational, Symbol, polygamma, solve, sqrt

x = Symbol('x')
y = Symbol('y')
r = Symbol('r', real=True)
k = Symbol('k', integer=True)
p = Symbol('p', positive=True)
m = Symbol('m', integer=True, nonnegative=True)
a = k**r + p*y + sqrt(r) + (k+r)**2 + polygamma(r, y) - Rational(1, 10)
f = r*x*(x**4 + 1/sqrt(m) - Float('0.1'))*a
roots = solve(f, x)
assert f.subs({r: 0, k: 1, y: 1, p: 1, m: 1, x: 2}) == 0
```

At these parameter values, `a = 29/10 - EulerGamma` is finite and the explicit
factor `r` is zero. Every finite complex `x` solves the specialized equation.
A directed ball check of the stored candidates at `m=1` encloses each modulus
strictly below one, so the list misses `x=2`, irrespective of last-bit rounding.
The source is seeded in
`tests/py/fuzz/document_seeds/solve-polygamma-zero-scale.json`.

Both sympy-Bela interfaces now decline the finite-list request when the
other factors are certified finite on the zero-scale specialization.

The standalone document replay substitutes an unrestricted symbol `a` for
that independent coefficient. For both `s=1` and `s=10**20`,
`solve(a*r*x*(x**4 + s/sqrt(m) - Float('0.1')), x)` then misses `x=10**6`
at `r=0, m=1, a=1`. All factors are finite there; exact ball bounds on
all returned candidates give modulus strictly below `10**6`. The failure
also occurred on both Bela interfaces before extending the zero-scale check.
The specialized equation has solution set `Complexes`.
