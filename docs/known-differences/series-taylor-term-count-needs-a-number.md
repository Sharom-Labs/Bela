# A symbolic Taylor term count crashes `series` and `nseries`

```python
from sympy import Symbol, cos, series

x = Symbol("x")
p = Symbol("p", positive=True)
series(cos(x**p), x, 0, 3)
cos(x**p).nseries(x, 0, 3)
```

The shared function expansion divides the requested order by the leading
power to choose a Taylor loop count. In the pinned version the quotient can
be symbolic (`3/p` here), but the expansion calls the Number method
`ceiling` on it and raises `AttributeError`.

There is no finite term count uniform in all positive `p`: as `p` tends to
zero, arbitrarily many terms of the cosine still lie below order three.
sympy-Bela declines an uncertified count with `NotImplementedError` rather than
crashing or guessing. Exact numeric counts still produce the requested
truncated expansion. The same decline applies to a nonliteral numeric
quotient if the engine has not proved its ceiling.
