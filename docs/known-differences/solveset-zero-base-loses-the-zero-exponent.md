# Solveset loses the zero exponent when an exponential base is zero

Verified on SymPy 1.14.0:

```python
from sympy import S, Symbol, solveset
x = Symbol('x')
solveset(S.Zero**x - 2**x, x)  # EmptySet
```

Rewriting `0**x` as an exponential with `log(0)` is not valid. In
particular, `0**0 = 2**0 = 1`, so zero solves the equation on both the
real and complex domains. For a fixed finite nonzero opposing base it
is the only root: off zero the zero-base power is either zero or
undefined, while the other power is finite and nonzero. sympy-Bela also
keeps the original condition when a symbolic base might specialize
to zero.

Regression: `tests/py/solvers/solveset/test_solveset_zero_fibers.py::test_zero_base_still_equals_a_nonzero_base_at_exponent_zero`.
