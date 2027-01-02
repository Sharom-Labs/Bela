# `TR12i` crashes on an unmatched tangent sum

SymPy 1.14.0 raises `KeyError(x + y)` when the numerator looks like the
numerator of a tangent-addition formula but the denominator has a different
pair of angles. This is a valid expression, not an invalid argument. The
missing lookup is internal to the rewrite.

```python
from sympy import symbols, tan
from sympy.simplify.fu import TR12i

x, y = symbols("x y")
expr = (tan(x) + tan(y)) / (1 - tan(x)*tan(1))
TR12i(expr)  # SymPy 1.14.0 raises KeyError(x + y)
```

sympy-Bela deliberately does not reproduce the crash. There is no matching
addition identity for the two angle pairs, so it returns the original
fraction, preserving its value and domain. The original hunt case uses a
nonzero symbolic angle in place of `1` and has the same outcome.

Replay input: [unmatched tangent sum](../../tests/py/fuzz/document_seeds/tr12i-crashes-on-an-unmatched-tangent-sum.json).
