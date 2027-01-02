# The degenerate piece of a Risch antiderivative drops a constant factor

In this example from the Rubi integration suite,
`integrate_hyperexponential` returns
`Piecewise((qa/qd, Ne(qd, 0)), (integrate(rest.subs(t, 1)), True))` for
the case where the denominator `qd` of the Risch differential equation's
solution vanishes, which is the case where the monomial `t = exp(eta)` is
constant. It substitutes `t = 1` there, which is right only when `eta`
itself vanishes, not merely its derivative:

```python
>>> integrate(x*exp(a + b*x), x)
Piecewise(((b*x - 1)*exp(a + b*x)/b**2, Ne(b**2, 0)), (x**2/2, True))
```

At `b = 0` the integrand is `x*exp(a)`, so the second piece should be
`x**2*exp(a)/2`. Likewise `(a + b*x)**4*exp(-a - b*x)` gets `a**4*x` for
`a**4*x*exp(-a)` (plus terms that vanish at `b = 0`), and
`x*sqrt(exp(a + b*x))` gets `x**2/2` for `x**2*sqrt(exp(a))/2`.
`manualintegrate` and `integrate(..., risch=False)` are right
(`Piecewise((..., Ne(b, 0)), (x**2*exp(a)/2, True))`).

The piece exists only when `Dt/t` is free of `x`. For the function `T(x)`
that `t` stands for (after `DE.backsubs`, as the final result writes it),
`T'/T = k` free of `x` and `Dt = 0` mean `k = 0`, so `T` is constant and
equals `T(0)`. sympy-Bela substitutes `t = T(0)` (`exp(a)`, `sqrt(exp(a))`)
when `T'/T` is free of `x` and `T(0)` is finite, and keeps SymPy's 1
otherwise (`crates/bela-core/src/integrals/risch/hyperexponential.rs`).
`exp(a/2)` would be wrong for `sqrt(exp(a))` with `Abs(im(a)) > pi`.

| Integrand | Bela `b = 0` piece |
|---|---|
| `x*exp(a + b*x)` | `x**2*exp(a)/2` |
| `x*exp(-a - b*x)` | `x**2*exp(-a)/2` |
| `(a + b*x)**4*exp(-a - b*x)` | `a**4*x*exp(-a) + 2*a**3*b*x**2*exp(-a) + ...` (the `b` terms vanish) |
| `x*sqrt(exp(a + b*x))` | `x**2*sqrt(exp(a))/2` |
| `x*exp(a*b + b*x)` | `x**2*exp(a*b)/2` |

Each piece was checked against the integrand at `b = 0` at 600 points
(real and complex `x` and `a`): the largest relative error is `2e-41`.
Pieces whose `t` really is 1 there (`x**2*exp(b*x)`, `x**3/3`) are
unchanged.

The seed-883 replay also reproduced the error after adding `1` to the
exponential phase. For `integrate(x*exp(a + 1 + b*x), x)`, the pinned
fallback still differentiates to `1` at `a=x=1, b=0`, instead of `exp(2)`.
Both Bela interfaces passed the exact checks for both parameter branches.
