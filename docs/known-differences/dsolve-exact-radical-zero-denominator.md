# `dsolve` divides by a zero integrating-factor difference

Replay seed: `tests/py/fuzz/document_seeds/dsolve-exact-radical-zero-denominator.json`.

Abbasi occurrences 5015, 11503 and 19978 repeat `r*y' + y + x - r = 0`,
where `r = sqrt(x**2 + a**2)`. The default exact solver in pinned SymPy
1.14.0 returns a quotient with denominator
`exp(asinh(x/a)) - Integral(exp(asinh(x/a))/r, x)`. For `a=1`, the
integral evaluates to `exp(asinh(x))`; the denominator is identically
zero even around the regular point `x=0`. The sympy-Bela baseline instead
returned an incorrect explicit factor (residual 3 at `a=1, x=0, C1=0`).

```python
import sympy as s

assert s.__version__ == "1.14.0"
x, a = s.symbols("x a")
y = s.Function("y")(x)
r = s.sqrt(x**2 + a**2)
answer = s.dsolve(r*y.diff(x) + y + x - r, y)
assert answer.lhs == y
assert s.denom(answer.rhs).subs(a, 1).doit() == 0
assert r.subs({a: 1, x: 0}) == 1
```

On the regular chart `r != 0` and `x+r != 0`, use the signed factor
`r-x`. Its derivative is `-(r-x)/r`, while `log(x+r)` has derivative
`1/r`. Hence `y=(r-x)*(C1+log(x+r))` satisfies the original equation.
On the other regular chart `r=-x != 0`, the equation instead reduces
to `x*y' - y = 2*x`.
