# Powers of rounded expressions can ignore one-sided jumps

Pinned SymPy 1.14.0 gives `4` for the left limit of `2**floor(x)` at `2`.
The floor is `1` throughout `1 < x < 2`, so the left limit is `2`. For the
left limit of `frac(x)**x` at `1`, it gives `exp(-1)` instead of `1`:
`frac(x)` equals `x` throughout `0 < x < 1`.

Bela selects the rounded expression on the requested side before
computing the limit of the power. It retains the varying part of the
fractional part, so that, for example, `frac(x)**(1/x)` tends to `E` from
below at zero: there it is `(1+x)**(1/x)`.

```python
import sympy

x = sympy.Symbol('x')
sympy.limit(2**sympy.floor(x), x, 2, dir='-')
sympy.limit(sympy.frac(x)**x, x, 1, dir='-')
```
