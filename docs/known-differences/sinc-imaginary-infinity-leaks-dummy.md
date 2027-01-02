# Sinc at imaginary infinity leaks an internal dummy

Pinned SymPy 1.14.0 returns an expression with a new free dummy instead
of the value of the limit:

```python
from sympy import I, Symbol, limit, oo, sinc

x = Symbol('x')
f = sinc(I*x)
result = limit(f, x, oo)
assert result == oo  # SymPy 1.14.0 instead returns sinc(I/_w)
```

For real nonzero `x`, `sinc(I*x) = sinh(x)/x`, which tends to positive
infinity at both real ends. A finite offset independent of `x` does not
change the limit. Seed 883 reproduced the error on historical case
`:1471` and its literal mutation, with `EulerGamma*x` in place of `x`
and an offset polynomial in the parameters.

Before the fix both sympy-Bela interfaces returned `sinc(I*oo)` in the
result. The shared limit engine now uses the hyperbolic form for known
nonzero imaginary slopes at infinity. See
[`test_limit_sinc.py`](../../tests/py/series/limits/test_limit_sinc.py).

Changing the nonzero slope preserves the error; this variant also serves
as a literal-mutation seed:

```python
f = sinc(2*I*x)
result = limit(f, x, oo)
assert result == oo
```
