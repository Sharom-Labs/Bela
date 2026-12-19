# The inverse-power series of scaled Ei drops its leading term

Pinned SymPy 1.14.0:

```python
from sympy import Ei, Symbol, exp, oo
x = Symbol('x')
f = x*exp(-x)*Ei(x)
assert f.series(x, oo, 4).removeO() == 0
```

The result is only `O(exp(x)/x**5)`. That estimate grows; it is not a
four-term inverse-power expansion. In particular, the missing constant
is 1, independently of the result of any symbolic limit routine.

For real `x > 1`, the defining derivative is `Ei'(x) = exp(x)/x`.
Integrate from 1 to `x` and integrate by parts `n` times. The upper
endpoint terms, after multiplication by `x*exp(-x)`, are exactly
`sum(k!/x**k, k=0..n-1)`. The lower endpoint contributes an exponentially
small term. For the integral remainder, split `[1,x]` at `x/2`: the lower
part is exponentially small after scaling, and on the upper part
`u^(-n-1) <= (2/x)^(n+1)`. This proves a remainder of `O(x**(-n))`.

The fixed series keeps the cancelling exponential with `Ei` before
changing to the reciprocal coordinate. For `n=4` the result is
`1 + 1/x + 2/x**2 + 6/x**3 + O(x**(-4), (x, oo))`.
