# The zeta function of a very large order raises an error

Pinned SymPy 1.14.0 expands `zeta` at every even positive and every odd
negative integer into a Bernoulli number at construction. An order such as
`-2**64 - 1` then raises `OverflowError`, and `1 - 2**61` a `MemoryError`,
although the function is finite and rational there.

sympy-Bela keeps the call unevaluated above a fixed order. It can still be
evaluated numerically where the result can be represented; `zeta(10**6)`
differs from 1 by less than `2**(2 - 10**6)`.

```python
from sympy import Integer, zeta

zeta(-Integer(2**64 + 1))
```
