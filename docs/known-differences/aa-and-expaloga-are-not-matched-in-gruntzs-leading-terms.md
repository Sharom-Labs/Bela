# `a**a` and `exp(a*log(a))` are not matched in Gruntz's leading terms

The example was reproduced in SymPy 1.14 and the development branch available
at the time of testing.

```python
>>> limit((x**a - a**x)/(x**x - a**a), x, a)
-1
>>> limit((x**a - a**x)/(x - a), x, a)
oo*sign(a**a - exp(a*log(a)))
```

By l'Hôpital the first is `(1 - log(a))/(1 + log(a))` (numerically at
`x = a + 10**-20` for `a = 2, 1/2, 5, 1 + 2*I`, to 15 digits) and the second
`a**a*(1 - log(a))`. With a numeric `a` SymPy is right. In `mrv_leadterm`
the series of a power whose exponent varies, `B(w)**E(w)`, gives its value
at the point as `exp(E(0)*log(B(0)))`, while the series of `B(w)**a`, or a
constant `a**a`, gives `a**a`. Nothing identifies the two, so the constant
terms `exp(a*log(a)) - a**a` of numerator and denominator count as nonzero
leading coefficients (their ratio is the `-1`).

When the expression being expanded has a power with a varying exponent,
sympy-Bela writes every power with a symbolic exponent free of the variable,
`b**e`, as `exp(e*log(b))` (its definition) before the expansion, so equal
values cancel, and writes `exp(e*log(B(0)))` back as `B(0)**e` in the
coefficient (`gz_constant_pows_as_exp` in
`crates/bela-core/src/build/series/gruntz.rs`). Tested by
`tests/py/series/test_verified_limit_fixes.py`.

The generic first-order ratio also needs a stationary-center exception.
For `a = exp(-1)`, the slope of `x**x` at `a` is zero, so the denominator
starts at order two with coefficient `a**a/(2*a)`. The numerator still
starts at order one with coefficient `2*a**a`. Thus the quotient is
asymptotic to `4*a/(x-a)`: the right limit is `oo`, the left `-oo`.
In the seed-883 pre-fix replay, pinned SymPy returned `-1` and both
Bela interfaces returned a generic rational expression that specialized
to `zoo` from either side. The Bela quotient path now retains the
stationary branch, separate from its ordinary-center formula.
