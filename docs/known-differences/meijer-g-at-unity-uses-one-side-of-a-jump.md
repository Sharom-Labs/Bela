# A Meijer G at unity can take the value of one side of a jump

`meijerg([[], [1]], [[0], []], z)` is the inverse Mellin transform of
`1/s`: it is 1 for `0 < z < 1` and 0 for `z > 1`. At `z = 1` the contour
integral does not converge; its symmetric limit is `1/2`. Pinned SymPy
1.14.0 expands it to 0 there, and the mirrored
`meijerg([[1], []], [[], [0]], 1)` to 1. The two one-sided expansions
agree on the unit circle only if the real part of the sum of the lower
parameters minus the sum of the upper ones is less than -1, and here it
is -1 or more.

sympy-Bela leaves the function unevaluated at unity where that condition is
known to fail. With symbolic parameters it uses the generic formula.

```python
from sympy import S, hyperexpand, meijerg

hyperexpand(meijerg([], [1], [0], [], S.One))
```
