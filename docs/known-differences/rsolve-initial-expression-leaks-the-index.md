# `rsolve` lets the recurrence index leak into a fitted constant

sympy-Bela evaluates each initial-value expression at the index of its own key
before fitting the solution or verifying the recurrence. For example,
`{f(1): binomial(2*n + 1, 3)}` means `f(1) = 1`. Symbols other than the
recurrence index are not substituted.

```python
from sympy_bela.sympy import Function, Symbol, binomial, rsolve

n = Symbol("n", integer=True)
f = Function("f")
eq = (-16*n**2 + 32*n - 12)*f(n-1) + (4*n**2 - 12*n + 9)*f(n)
solution = rsolve(eq, f(n), {f(1): binomial(2*n + 1, 3)})
```

The solution is equivalent to `4**(n - 1)*(2*n - 1)` and gives `1, 12, 80, 448`
at indices 1 through 4. For integer `n >= 1`, the coefficient of `f(n)` is
`(2*n - 3)**2`, which is nonzero. The recurrence reduces to
`f(n) = 4*(2*n - 1)/(2*n - 3)*f(n - 1)`. Substituting the solution gives
exactly this ratio and `f(1) = 1`, so the solution is unique.

In contrast, SymPy 1.14.0 lets the unevaluated expression for `f(1)` leak
into the fitted constant. The pinned SymPy test expects
`2**(2*n)*n*(2*n - 1)**2*(2*n + 1)/12`, which gives `f(1) = 1` but
`f(2) = 120`. Its residual at index 2 is 108, not zero.
