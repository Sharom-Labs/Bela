# `solveset` loses the period of a constant to an imaginary power

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import I, S, Symbol, solveset
x = Symbol('x')
solveset(2**(I*x) - 1, x, S.Reals)   # {0}
```

`2**(I*x) = exp(I*x*log(2))` is 1 for every `x = 2*n*pi/log(2)`. The real
inversion takes one logarithm of the target, which is right only for a real
exponent.

sympy-Bela inverts such a power as the exponential it is, with all logarithms of
the target, and keeps the real solutions.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_constant_to_a_nonreal_power_keeps_the_period`.
