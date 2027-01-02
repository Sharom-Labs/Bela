# An improper integral of a nonnegative reciprocal acquires an imaginary part

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import Abs, Symbol, integrate
x = Symbol('x', real=True)
print(integrate(1/Abs(x), (x, -1, 1)))  # oo + I*pi, not oo
```

sympy-Bela applies the correction on ordinary real integration paths with
finite real literals or infinite bounds and default options. The sign
of a finite floating-point bound is sufficient to decide whether the path
reaches zero. A path reaching zero or infinity gives signed infinity
according to its orientation; `integrate(1/Abs(t), (t, oo, -1))` gives
`-oo` even with undeclared `t`. Other reciprocal powers and
Cauchy principal values are not covered.

Split at the sole singularity, zero. For every real `0 < e < 1`, each
cutoff integral on `[-1,-e]` and `[e,1]` is `-log(e)` (change variable
`u = -x` on the left). Both limits are positive infinity. The ordinary
improper integral is therefore `oo`, not a finite principal value, and no
piece traverses a complex logarithm branch. The endpoints ±1 are regular
and orientation is increasing. This establishes the full result without
using the wrong reference as an oracle or relying on cancellation.

Regression: `tests/py/integrals/integrals/test_integrals.py::test_reciprocal_absolute_value_diverges_at_zero_or_infinity`.
