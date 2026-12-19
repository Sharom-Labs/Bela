# Check the claim, not just the output

Check a proposed solution in the original equation, a factorization by
multiplication, and an antiderivative by differentiation on its domain.
For a parameterized expression, check the exceptional parameter values
separately: a formula that divides by `a` does not describe the case
`a = 0`.

On selected `solve` calls, `bela={"conditions": True}` returns the ordinary
result and the conditions under which the input is defined. For example,
`(x + 1)/y = 0` gives `x = -1` but is defined only when `y != 0`. Input
conditions are distinct from the conditions under which a candidate solves
the equation.

See the [compatibility notes](../differences-from-sympy.md) for known
mathematical and display differences.
