# Monotonicity tests can recurse on `floor`

SymPy 1.14.0 raises `RecursionError` for this monotonicity query:

```python
from sympy import Interval, Symbol, floor, is_increasing

x = Symbol('x', real=True)
is_increasing(floor(x), Interval(0, 2), x)
```

The result is true: taking the floor cannot reverse the order of two real
numbers. The floor is not strictly increasing on this interval, since
`floor(0) = floor(1/2)`. A negative affine slope reverses the weak direction.
The ceiling has the same monotonicity law.

The reverse weak direction holds as well on an interval confined to one
step. For example `floor` is constant on `[0, 1)` but not on `[0, 1]`.
sympy-Bela uses this order argument for rational affine floor and ceiling on
real intervals with rational or infinite bounds rather than invoking
its derivative and singularity machinery.
