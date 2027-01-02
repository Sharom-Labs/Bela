# `series` drops a flat numerator before exponential cancellation

With pinned SymPy 1.14.0, let `t = exp(-1/x**2)` and
`f = (exp(t) - 1)/t`. Both `f.series(x, 0, 4)` and
`f.nseries(x, 0, 4)` return `O(x**4*exp(x**(-2)))`. This growing bound
is true as a big-O inequality, but does not supply the requested
ordinary jet: in particular it hides the nonzero constant term.

For real `x != 0`, `0 < t < 1`. Taylor's theorem gives
`|(exp(t)-1)/t - 1| <= e*t/2`. For each integer `j >= 0`, the
positive-term exponential series gives `t <= j! |x|^(2*j)`.
Thus the analytic quotient is `1 + O(x**4)` (indeed, `1` plus a
remainder smaller than every ordinary power on either real side).
A flat numerator cannot be truncated in the ordinary scale *before*
its exponentially growing reciprocal is accounted for.

```python
from sympy import Symbol, exp
x = Symbol('x')
t = exp(-1/x**2)
print(((exp(t) - 1)/t).series(x, 0, 4))  # O(x**4*exp(x**(-2)))
```

The sympy-Bela suite witness is in the `test_exp` adoption in
`just/reference/sympy_adoptions.py`; its native counterpart tests both
series APIs and both real sides. The production rule requires a matched
reciprocal and a provably decaying rational inverse monomial on the
positive real ray, after the ordinary series direction normalization.
