# Risch log dependence loses the principal branch

Found in the cached Abbasi Summer 2024 suite, `Hebisch_Problems#7449`.
Here is a smaller witness, reproduced with pinned SymPy 1.14.0 and with
sympy-Bela `27b22faf7`:

```python
from sympy import I, Symbol, diff, exp, integrate, log, pi

x = Symbol('x')
f = log(x) + log(x*exp(x))
F = integrate(f, x)
assert F == x**2/2 + 2*x*log(x) - 2*x
assert abs(complex((diff(F, x) - f).subs(x, 4*I).evalf()) - 2j*float(pi)) < 1e-12
```

The witness is not on a cut: the unwrapped argument of `x*exp(x)` at
`x = 4*I` is `pi/2 + 4`, strictly between `pi` and `3*pi`. The principal
log subtracts `2*pi*I`. Thus `F' - f` is exactly `2*pi*I` throughout a
neighbourhood, not merely a floating-point discrepancy. On the positive
real axis the same residual vanishes.

The formal differential-field rewrite in Risch's logarithm extension
identifies logarithms whose derivatives differ by the derivative of a
tower element. This is useful on a fixed branch, but the replacement's
constant of integration can differ between open branch regions. Restoring
it in a primitive requires branch tracking across the whole extension.
In a verified checker, agreement at selected points cannot establish that
the discarded logarithm was harmless elsewhere.

## Adopted primitive corrections

For the four reviewed indefinite integrands, use integration by parts without
expanding any principal logarithm. Write `L=log(x)`, `M=log(-x**2)`,
`N=log(x*exp(x))`, `P=log(x**4)` and `Q=log(-exp(x))`.

| Integrand | Primitive |
|---|---|
| `Q` | `x*Q - x**2/2` |
| `L*M` | `x*(L*M - M - 2*L + 4)` |
| `L+N` | `x*(L+N) - x**2/2 - 2*x` |
| `L+P` | `x*(L+P - 5)` |

Differentiate using `Q'=1`, `M'=2/x`, `L'=1/x`, `N'=1+1/x`,
`P'=4/x`; these are local identities, not substitutions for the values of
logarithms. For real `x`, `Q=x+I*pi`. On each half-line, `L=log(abs(x))`
plus `I*pi` on the negative half, `M=2*log(abs(x))+I*pi`, `N=L+x` and
`P=4*log(abs(x))`. These identities show why pinned's `Q` and `L+N`
outputs are retained for explicitly real `x`. The new forms preserve the
correct generic complex branches too. For `L*M` and `L+P` the negative-real
residuals of pinned SymPy at `-2` are nonzero; for `Q` and `L+N` use `4*I`.
The exact old outputs and off-cut Arb witness points are registered in
`just/reference/sympy_adoptions.py`.

The rules are used in `sympy-correct`, native Rust/C, and verified integration.
Strict Python integration keeps the pinned literals. This is not a general
branch-aware Risch algorithm; the full Hebisch suite expressions do not match
the new rules.
