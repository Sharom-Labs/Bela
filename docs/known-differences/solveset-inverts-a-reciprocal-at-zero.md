# `solveset` inverts a reciprocal at 0

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import S, Symbol, sin, solveset
x = Symbol('x')
solveset(sin(1/x), x, S.Reals)
# Union(ImageSet(Lambda(_n, 1/(2*_n*pi)), Integers),
#       ImageSet(Lambda(_n, 1/(2*_n*pi + pi)), Integers))
```

`sin(u) = 0` at `u = 2*n*pi`, and `1/x = u` has the solution `1/u` only for
`u != 0`. The first image has the member `1/0 = zoo` at `n = 0`, in a set of
real numbers. The same happens for other functions and negative powers, such
as `tan(1/x)` and `sin(1/x**2)`.

sympy-Bela removes 0 from the targets of a negative power; here `n = 0` is taken
out of the integers.

Regression: `tests/py/solvers/solveset/test_solveset_principal_branches.py::test_zero_is_no_value_of_a_negative_power`.
