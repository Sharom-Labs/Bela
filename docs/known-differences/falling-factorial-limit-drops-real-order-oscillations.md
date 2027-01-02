# Falling-factorial limits drop real-order oscillations

Pinned SymPy 1.14.0 can return an expression containing an internal
Gruntz dummy for the limit of
`p**sinc(ff(10, x) + x + n + 1/r**2)` as `x -> oo`, with `p` positive,
`n` negative and `r` real. The sympy-Bela interfaces formerly returned 1.
Neither is the limit. For the counterexample choose `p=2, n=-2, r=1`:

```python
from sympy import ff, limit, oo, sinc, Symbol
x = Symbol('x')
f = 2**sinc(ff(10, x) + x - 1)
print(limit(f, x, oo))
```

The real-order falling factorial is `10! / Gamma(11-x)`. At integers
`x >= 11` it vanishes, so the values on that sequence tend to 1. At
`x=10.5+m` for odd positive integers `m`, `Gamma(11-x)` is negative.
By the gamma recurrence the magnitude of its reciprocal grows by factors
`j-1/2`, so eventually the factorial is more negative than `1-x`.
By continuity, there is a zero of `ff(10,x)+x-1` between each sufficiently
large such half-integer and its neighboring integer. The original expression
is exactly 2 at those zeros, so the limit does not exist.

Replacing the factorial by its integer-order asymptotic rule suppresses
these excursions. Bela now refuses that rule for real-order limits with
nonnegative integer bases and retains the unevaluated limit.
Historical seed-877 replay: `:253` and the `1/r` mutant. The documentation
seed is `tests/py/fuzz/falling_factorial_sinc_limit.json`.
