# Constructors apply generic-parameter values at special parameters

Pinned SymPy 1.14.0 evaluates several functions on construction with a rule
that holds for a generic value of a symbolic parameter but not for all of
them. At the parameter values listed below, the constructed and specialized
values differ:

| Constructed | SymPy 1.14 | Parameter values giving a difference | Value at specialization |
|---|---|---|---|
| `zeta(s, oo)` | `0` | `re(s) <= 1` | `zeta(s, a) ~ a**(1 - s)/(s - 1)` (DLMF 25.11.43): `-oo` for real `s < 1`, no limit on `re(s) = 1` |
| `lowergamma(a, 0)` | `0` | `re(a) <= 0` | `lowergamma(a, x) ~ x**a/a` near 0 with poles at `a = 0, -1, ...` (DLMF 8.2.6, 8.2.7) |
| `chebyshevt(n, oo)`, `chebyshevu(n, oo)`, `legendre(n, oo)`, `hermite(n, oo)`, `hermite_prob(n, oo)`; the same at `-oo`, and `laguerre(n, oo)` | `oo`; `(-1)**n*oo` at `-oo` and for `laguerre` | `n = 0` | `1` (also `0` for `chebyshevu` at `n = -1`) |
| `gegenbauer(n, -1, x)` | `0` | `n = 0, 1, 2` | `1`, `-2*x`, `1`: the generating function of `C^(-1)_n` is `1 - 2*x*r + r**2` |
| `hermite_prob(n, 0)` | `sqrt(pi)/gamma((1-n)/2)` | `n = 2` | `-1`, as `hermite_prob(2, x) = x**2 - 1` |
| `atan2(y, oo)` | `0` | `y = oo`, `-oo`, `nan` | undefined (`nan`) |
| `log2(2**x)`, `log10(10**x)` (`sympy.codegen.cfunctions`) | `x` | `abs(im(x))*log(2) > pi` | at `x = 2*pi*I/log(2)`, `2**x = 1` and `log2(1) = 0` |
| `elliptic_pi(1, z, m)` | `elliptic_f(z, m) + (sqrt(1 - m*sin(z)**2)*tan(z) - elliptic_e(z, m))/(1 - m)` | `m = 1` | `(sec(z)*tan(z) + log(sec(z) + tan(z)))/2`, finite for `abs(z) < pi/2` |
| `elliptic_pi(n, z, 0)` | `atanh(sqrt(n - 1)*tan(z))/sqrt(n - 1)` | `n = 1`; and every `n` once `abs(re(z)) > pi/2` | `tan(z)` at `n = 1`; past `pi/2` the integral gains `2*elliptic_pi(n, 0)` per half turn, which `tan` cannot see |

```python
from sympy import S, Symbol, gegenbauer, legendre, lowergamma, oo, zeta

n, s, a, x = Symbol('n'), Symbol('s'), Symbol('a'), Symbol('x')
print(zeta(s, oo).subs(s, S.Half))           # 0; should be -oo
print(lowergamma(a, 0).subs(a, -S.Half))     # 0; should be zoo
print(legendre(n, oo).subs(n, 0))            # oo; should be 1
print(gegenbauer(n, -1, x).subs(n, 0))       # 0; should be 1
```

Numerically, with mpmath at 40 digits: `zeta(0.5, 10**8) = -19999.99995...`
and `zeta(-1, 10**6) = -4.999995e11`, both tending to `-oo`;
`gammainc(-0.5, 0, 1e-20) = -2.0e10`, tending to infinity;
`ellippi(1, 0.5, 1) = 0.57237323646886...` matches the closed form in the
table; and `ellippi(0.5, 2.5, 0) = 3.75561552030998...`, while SymPy's
closed form gives `-0.68726741784838...`. SymPy is not even consistent with
itself for the Gegenbauer case: `gegenbauer(2, a, x).subs(a, -1)` is `1`.

SymPy's own suite asserts the values in the generic form
(`test_spec_polynomials.py`, `test_gamma_functions.py`,
`test_trigonometric.py`, `test_cfunctions.py`), so the SymPy dialect keeps
most of them for a symbolic parameter. It corrects the Hermite normalization:
the identity `He_n(x) = 2**(-n/2)*H_n(x/sqrt(2))` gives
`He_n(0) = 2**(n/2)*sqrt(pi)/gamma((1-n)/2)`, including `He_2(0) = -1`.
It also keeps `elliptic_pi(n, z, 0)` for a `z` that may lie past `pi/2`, as the
tangent formula is wrong there for every `n`, not only for special ones.
Where the parameter is a given number sympy-Bela returns the defined value instead;
that half is on the page
[constructors give wrong values at exceptional numbers](constructors-give-wrong-values-at-exceptional-numbers.md).
The native API must not reproduce any of the generic rules: T0414 and T0415
record each one as a native requirement.

The replay seed is
`tests/py/fuzz/document_seeds/constructors-apply-generic-parameter-values-at-special-parameters.json`:
`gegenbauer(m, -1, x)` for a nonnegative integer `m`, which SymPy constructs as
`0`; at `m = 0` it should be `1`.
