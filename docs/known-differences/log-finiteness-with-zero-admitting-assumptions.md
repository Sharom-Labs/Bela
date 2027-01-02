# Log finiteness must allow for zero

SymPy 1.14.0 can report `log(x).is_finite is True` when `x` is an integer,
nonnegative, or real with no nonzero assumption. For example:

```python
from sympy import Symbol, log
x = Symbol('x', integer=True)
assert log(3*x, evaluate=False).is_finite is True
```

The admissible point `x=0` is a pole, whereas `x=1` makes the logarithm
finite. The universal answer is not determined by the assumptions.
sympy-Bela already requires the argument to be finite **and** nonzero for a
true answer. The holds, rational scale factors and assumptions were
varied in the replay; the zero and nonzero witnesses are exact.
