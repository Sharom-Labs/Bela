# A modulo limit discards a symbolic modulus

Verified on SymPy 1.14.0:

```python
from sympy import Mod, limit, oo, symbols
x, a = symbols('x a')
limit(Mod(x, a), x, oo)  # oo
limit(Mod(2*x, a), x, oo)
```

For each fixed nonzero real `a`, `Mod(x, a)` is bounded in magnitude by
`Abs(a)`; substituting `a=2` exposes an oscillating remainder between 0 and
2, not positive infinity. An unassumed symbol need not be a valid real
modulus, so sympy-Bela leaves this limit unevaluated until specialization.

Regression: `tests/py/series/limits/test_limit_fractional_part.py::test_modulo_at_infinity_does_not_discard_a_symbolic_modulus`.
