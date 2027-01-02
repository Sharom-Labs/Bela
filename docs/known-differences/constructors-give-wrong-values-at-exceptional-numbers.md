# Constructor results at exceptional inputs

For these calls, SymPy 1.14.0 returns a value that differs from the indicated
limit or exact value, returns `nan`, or raises an exception. The table gives
the value used by both sympy-Bela interfaces and the evidence for it.

| Call | SymPy 1.14 | Correct | Why |
|---|---|---|---|
| `riemann_xi(-2)`, `riemann_xi(-4)`, ... | `nan` | `riemann_xi(3)`, `riemann_xi(5)`, ... | xi is entire and `xi(s) = xi(1 - s)`; at `s = -2*k` a trivial zero of `zeta(s)` meets a pole of `gamma(s/2)`, which SymPy multiplies out to `0*zoo` |
| `zeta(1/2, oo)`, `zeta(0, oo)`, `zeta(-1, oo)` | `0` | `-oo` | `zeta(s, a) ~ a**(1 - s)/(s - 1)` as `a -> oo` (DLMF 25.11.43) |
| `zeta(1/2 + I, oo)` | `0` | `zoo` | the modulus grows like `a**(1/2)` while the phase turns |
| `zeta(Float(1), oo)` | `0` | `zoo` | the pole at `s = 1`, as SymPy already gives for `zeta(1, oo)` |
| `lowergamma(-1/2, 0)`, `lowergamma(0, 0)`, `lowergamma(-1, 0)` | `0` | `zoo` | `lowergamma(a, x) ~ x**a/a` near 0, with poles at `a = 0, -1, ...` (DLMF 8.2.6, 8.2.7) |
| `lowergamma(nan, 0)` | `0` | `nan` | `nan` must stay `nan` (`lowergamma(oo, 0) = 0` stays: it is 0 for every `a > 0`) |
| `gegenbauer(0, -1, x)`, `gegenbauer(1, -1, x)`, `gegenbauer(2, -1, x)` | `0` | `1`, `-2*x`, `1` | the generating function of `C^(-1)_n` is `1 - 2*x*r + r**2`; SymPy's own `gegenbauer(k, a, x).subs(a, -1)` agrees |
| `atan2(oo, oo)`, `atan2(-oo, oo)`, `atan2(nan, oo)`, `atan2(oo, -oo)` | `0`, `0`, `0`, `pi` | `nan` | two unbounded coordinates fix no direction, and `nan` must stay `nan` |
| `chebyshevu(-1/2, x)`, `chebyshevu(-5/2, x)`, `chebyshevu(Float(-1), x)` | `TypeError` | `chebyshevu(-1/2, x)`, `-chebyshevu(1/2, x)`, `0` | the reflection `U_(-n-2) = -U_n` negates the `None` that a non-Integer order gives |
| `elliptic_pi(1/2, 5/2, 0)` | `sqrt(2)*atan(sqrt(2)*tan(5/2)/2)` = `-0.687...` | `3.7556155203...` (unevaluated) | the closed form is the integral only for `abs(z) < pi/2` |

Checked with mpmath at 50 digits: the defining product
`s*(s - 1)*pi**(-s/2)*gamma(s/2)*zeta(s)/2` at `s = -2 + 10**-25` is
`0.5739398940467555133752...`, which is `3*zeta(3)/(2*pi)`, the value of
`riemann_xi(3)`; `zeta(0.5, 10**8) = -19999.99995` and
`gammainc(-0.5, 0, 1e-20) = -2.0e10`; `ellippi(0.5, 2.5, 0) =
3.755615520309983244...`.

```python
from sympy import Rational, atan2, elliptic_pi, gegenbauer, lowergamma, nan, oo, riemann_xi, zeta, Symbol

x = Symbol('x')
print(riemann_xi(-2))                      # nan; should be riemann_xi(3)
print(zeta(Rational(1, 2), oo))            # 0; should be -oo
print(lowergamma(Rational(-1, 2), 0))      # 0; should be zoo
print(gegenbauer(0, -1, x))                # 0; should be 1
print(atan2(nan, oo))                      # 0; should be nan
print(elliptic_pi(Rational(1, 2), Rational(5, 2), 0).evalf())  # -0.687...; should be 3.7556...
```

No SymPy suite or doctest asserts these values. For a symbolic parameter the
SymPy dialect keeps SymPy's generic rule, as described on
[constructors apply generic-parameter values at special parameters](constructors-apply-generic-parameter-values-at-special-parameters.md).
Regression tests: `tests/py/functions/test_construction_special_values.py`.

The replay seed is
`tests/py/fuzz/document_seeds/constructors-give-wrong-values-at-exceptional-numbers.json`:
`riemann_xi(-2)`, which SymPy constructs as `nan`.


## Equality need not call a numeric backend on a held nonfinite input

For `Ne(0, harmonic(zoo))` and `Eq(0, uppergamma(I, zoo))`, upstream
calls a numerical backend which raises `ValueError`. Neither a directed
approach to infinity nor a backend value is specified: for example
`H_z = ψ(z+1) + γ` grows logarithmically on the positive axis, but has
poles at every negative integer. `zoo` does not pick a direction or a
sequence. Bela retains the relation rather than asserting either truth
value. An explicit request for numerical evaluation is unchanged. The
same applies to an order of `zoo`, and to a held incomplete gamma with
`nan` or unsigned infinity as one of its arguments.
