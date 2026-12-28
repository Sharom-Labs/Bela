# Check the claim, not just the output

Check a proposed solution in the original equation, a factorization by
multiplication, and an antiderivative by differentiation on its domain.
For a parameterized expression, check the exceptional parameter values
separately: a formula that divides by `a` does not describe the case
`a = 0`.

On selected `solve` calls, `bela={"conditions": True}` returns the ordinary
result and the conditions on the parameters that it needs. For example,
`a*x + b = 0` gives `x = -b/a` with the condition `a != 0`, and
`(x + 1)/y = 0` gives `x = -1` with the condition `y != 0`, because the
equation is undefined otherwise.

```python
import sympy_bela.sympy as s

a, b, x = s.symbols("a b x")
answer = s.solve(a*x + b, x, bela={"conditions": True})
assert answer.result == [-b/a]
assert answer.conditions == [s.Ne(a, 0)]
```

See the [compatibility notes](../differences-from-sympy.md) for known
mathematical and display differences.
