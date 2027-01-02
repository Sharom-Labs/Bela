# Limits through `li` drop the terms of its expansion at infinity

The example was reproduced in SymPy 1.14 and the development branch available
at the time of testing.

```python
>>> limit(log(x)*(log(x)*li(x)/x - 1), x, oo)
-oo
>>> limit(log(x)*li(x)/x - 1, x, oo)
-1
```

The values are 1 and 0: `li(x) = x/L*(1 + 1/L + 2/L**2 + O(1/L**3))` with
`L = log(x)`, so `L*li(x)/x - 1 = 1/L + 2/L**2 + ...`. At `x = 10**100`
(50 digits, mpmath) the two expressions are 1.00880 and 0.00438; at
`x = 10**1000`, 1.00087 and 0.00043. Two causes:

- `li._eval_nseries` returns `EulerGamma + log(log(z)) + sum(log(z)**k/(k*k!))`
  truncated after `n` terms wherever `z` goes. The sum converges for every
  `z`, but its truncation is a series only where `log(z) -> 0`. `Limit.doit`
  first tries `leadterm` of `e.subs(x, 1/x)`; with `li(1/x)` expanded this
  way (and its leading term left as `li(1/x)`, which Order treats as
  bounded) the sum's terms cancel against nothing and `-1` comes out, never
  reaching `gruntz`. The same truncation makes `series(li(2 + x), x)` equal
  `log(x + 2) + log(log(x + 2)) + EulerGamma` (0.904 at `x = 0`, against
  `li(2) = 1.045`).
- In `gruntz` the tractable form is `li(x) = x*_eis(log(x))`. After moving
  up, `mrv_leadterm` expands `-log(w)*_eis(-log(w)) - 1` with `logx` standing
  for `log(w)`. The factor `-log(w)` becomes the constant `-logx`, but
  `_eis` takes `Function._eval_as_leading_term`, which keeps `log(w)` inside:
  Order then sees `_eis(-log(w)) -> 0` beside a constant and drops the whole
  term against `-1`, although the product tends to 1.

sympy-Bela writes `log(w)` as `logx` inside `_eis`'s leading term when its
argument is a function of `log(w)` alone (the constant `_eis(-logx)`, as
`_eval_nseries` already treats it), and `li`'s series raises `PoleError` when
its argument tends to infinity (`Limit.doit` then uses `gruntz`) and is the
Taylor series of `li` at a regular point (finite, not 0 or 1). The form at 0,
which SymPy's tests check, is kept
(`crates/bela-core/src/build/special/series.rs`). Tested by
`tests/py/series/test_verified_limit_fixes.py`.

The same truncation is no series at `z0 = 1` either, where `li` has its
logarithmic singularity: `li(1 + x).series(x, 0, 4)` is
`log(x + 1)**3/18 + log(x + 1)**2/4 + log(x + 1) + log(log(x + 1)) +
EulerGamma`, with no order term and no power of `x`, and from below
(`dir='-'`, where `li` is real) its `log(log(x + 1))` adds `I*pi`
(`li(0.999) = -6.3310` against `-6.3310 + 3.1416*I`). With
`li(z) = Ei(log(z))` (equal on every branch, checked with mpmath at real
and complex points) and `log(z) -> 0`, Bela expands `Shi + Chi` of
`log(z)`, less `I*pi` when the leading term of `z - 1` is negative:
`EulerGamma + log(x) + x/2 - x**2/24 + x**3/72 + O(x**4)`, and
`EulerGamma + log(-x) + x/2 - x**2/24 + O(x**3)` from below (both checked
against `mpmath.li` at `x = 10**-3` along several directions).
