# `risch_integrate` reads `log(a**b)` as `b*log(a)`

This example from `test_risch_integrate` compares the two logarithmic forms
on the negative real axis. `DifferentialExtension._rewrite_logs`
replaces `log(a**b)` (`a` rational in `x`, `b` not an integer) by
`b*log(a)` "for better processing". The two differ by `2*pi*I*k(x)`, with
`k` integer-valued and locally constant; `k` is identically 0 only when
`b` is real and `a` positive, or `-1 < b <= 1`. Otherwise the integrand
itself is changed by a step function, whose integral is not constant:

```python
>>> integrate(log(x**x), x)
x**2*log(x)/2 - x**2/4
```

That is an antiderivative of `x*log(x)`, not of `log(x**x)`. At
`x = -29/11` (real; `log(x**x) = x*log(x) + 2*pi*I*k` with `k = 1` there)
the relative error is 0.725, and at `x = 123/55 + 164*I/55` 1.05 (30
digits, `|F' - f|/max(1, |F'|, |f|)`). The correct antiderivative,
by parts with `d/dx log(x**x) = log(x) + 1` (true everywhere), is
`x*log(x**x) - x**2*log(x)/2 - x**2/4`. Likewise `x*log(x**x)`,
`log(x**x)**2` and `log((x + 1)**x)/x` (relative errors 0.725, 0.96 and
0.749 at `x = -29/11`). `log(x**y)` happens to come out right, because
the back-substitution `y*log(x) -> log(x**y)` restores it.

bela (`crates/bela-core/src/integrals/risch/logpow.rs`) replaces such a
`log(a**b)` by `b*log(a) + C`, `C` a fresh constant, integrates in `x`
with `C` held constant, and puts `C = log(a**b) - b*log(a)` back. Since
that difference is locally constant, the result differentiates to the
integrand wherever `k` is continuous:

| Integrand | bela result |
|---|---|
| `log(x**x)` | `-x**2*log(x)/2 - x**2/4 + x*log(x**x)` |
| `x*log(x**x)` | `-x**3*log(x)/6 - x**3/9 + x**2*log(x**x)/2` |
| `log(x**x)**2` | the same construction (`C**2` terms expanded) |
| `log((x + 1)**x)/x` | `-x*log(x)*log(x + 1) + x*log(x + 1) - x + log(x)*log((x + 1)**x) + log(x + 1)` |

Each was checked at 400 random real and complex points (largest relative
error below `1e-34`). When the rewrite is an identity (`log(sqrt(x))`,
or `log(x**x)` with `x` positive) nothing changes, and neither does
`log(x**y)`. The guarded `test_risch_integrate` gets a reviewed
`TEST_EDITS` replacement.

An exact branch witness for both `log(x**x)` and `x*log(x**x)` is
`x = 4*I`. The imaginary part of `x*log(x)` is `4*log(4)`, strictly
between `pi` and `2*pi`: integrating `1/t` from `1` to `2` gives
`1/2 < log(2) < 3/4`. The principal logarithm of `x**x` therefore
subtracts `2*pi*I`. The derivative of the pinned result exceeds the
integrand by `2*pi*I` in the first case and differs by `-8*pi` in the
weighted case. The seed-883 replay certified both bela primitives on
regular branch cells and refuted both pinned results.
