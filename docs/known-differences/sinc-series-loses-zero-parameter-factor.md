# Sinc series loses an identically zero argument after specialization

SymPy 1.14.0 rewrites the following sinc germ to a sine quotient:

```python
from sympy import sinc, symbols

x, y = symbols('x y')
f = sinc((x + 1)*(y + 1))
assert f.nseries(x, 0, 3).subs(y, -1) == 1  # instead gives nan
```

When `y=-1`, the argument is zero for every `x`, not just at the
expansion center. The original function is identically 1. The quotient
has a zero denominator throughout the punctured neighborhood, so it
is not a germ on this parameter fiber.

Record `:966` and its scale mutation reproduce this issue at
`p=1, y=-1-GoldenRatio`. Both sympy-Bela interfaces previously produced
Taylor coefficients that also specialize to `nan`. They now decline
the unresolved expansion; specializing first gives the correct
constant series.

Replay seed: `tests/py/fuzz/document_seeds/sinc-series-zero-factor.json`.
