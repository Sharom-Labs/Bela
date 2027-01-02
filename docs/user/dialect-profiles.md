# SymPy compatibility

sympy-Bela has one SymPy-compatible profile. It preserves the compatible API
but does not reproduce verified mistakes. See [known differences](../differences-from-sympy.md)
for the intentional changes. Compatibility calls do not enable verified
mode.

```python
import sympy_bela.sympy as s

x = s.Symbol("x")
primitive = s.integrate(x**2, x)
assert primitive.diff(x) == x**2
```
