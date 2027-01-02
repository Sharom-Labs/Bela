# Checked CRT can return a period that omits solutions

Pinned reference: SymPy 1.14.0. With the default `check=True`,
`crt` handles overlapping positive moduli, but the fast path checks
only that its first component is a solution. That does not certify
its second component as the period of the solution class.

```python
import sympy
from sympy.ntheory.modular import crt, solve_congruence

assert sympy.__version__ == "1.14.0"
x, period = crt([4, 6], [0, 0])
assert (x, period) == (0, 24)
assert solve_congruence((0, 4), (0, 6)) == (0, 12)
assert x % 4 == x % 6 == 0
assert 12 % 4 == 12 % 6 == 0
assert (12 - x) % period != 0
```

An integer is a solution iff it is divisible by both 4 and 6,
equivalently by `lcm(4, 6) = 12`. The pinned answer omits 12 and every
other odd multiple of 12.

sympy-Bela returns the exact period and reduces the witness modulo that
period before applying `symmetric`. The unchecked, explicitly
coprime-only path and the low-level `gf_crt`, `crt1`, and `crt2` are unchanged.
