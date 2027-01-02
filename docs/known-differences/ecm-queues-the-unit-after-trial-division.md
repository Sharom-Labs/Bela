# `ecm` queues the unit after trial division

SymPy 1.14.0 passes the remaining cofactor to its elliptic-curve phase even
when trial division has left only `1`. There is no factor left to find, and
its random curve selection cannot draw an integer from the resulting empty
range. `ecm(12, max_curve=0)` instead asks for larger bounds, although no
curves are needed. A negative argument suffers the same problem with a
negative cofactor.

```python
from sympy.ntheory import ecm

ecm(12)      # SymPy raises ValueError from randint(6, 0)
ecm(1)       # Same error, despite 1 having no prime factors
ecm(-6)      # SymPy raises ValueError from randint(6, -2)
```

sympy-Bela deliberately returns the distinct positive prime divisors of the
input's magnitude, as `primefactors` does. In these examples the sets are
`{2, 3}`, `set()`, and `{2, 3}`. This also applies with zero permitted curves
when trial division alone is enough. Zero has no finite prime factorization
and still raises `ValueError`.

Replay input: [trial division exhausts the cofactor](../../tests/py/fuzz/document_seeds/ecm-queues-the-unit-after-trial-division.json).
