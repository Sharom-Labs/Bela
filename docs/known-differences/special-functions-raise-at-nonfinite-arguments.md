# Special functions raise at nonfinite arguments

With mpmath 1.3, SymPy's numerical evaluation of many special functions fails
or never ends when an argument is infinite or undefined:

```python
besselj(0, nan).evalf()     # ValueError: cannot convert inf or nan to int
lowergamma(oo, 1).evalf()   # ValueError
polylog(2, I*oo).evalf()    # does not return
```

The same errors come out of operations that only look at a value on the way:
`besselj(0, nan) > 0`, `sqrt(besselj(0, nan)**2)`, `floor(lowergamma(oo, 1))`,
and assumption queries.

There is no number at such an argument, and asking for one is not a mistake of
the caller. In sympy-Bela `evalf` gives `nan`, relations and roundings stay as they
are written, and assumption queries answer `None`. Where the function has a
limit that mpmath returns, that value is unchanged: `erf(oo)` is `1`, and
`LambertW(oo*I).evalf()` is `oo + 1.5707963267949*I`.

In a printed sum, such a term is ordered like a NaN, after the numbers, as
SymPy does for `erf(zoo)`. A matrix entry without a value is never a pivot: `rank`, `rref`,
and `inv` raise a `ValueError` that they cannot decide whether it is zero.

Tests: `tests/py/functions/special/test_nonfinite_evalf_never_raises.py`.
