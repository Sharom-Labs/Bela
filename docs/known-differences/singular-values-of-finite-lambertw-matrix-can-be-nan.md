# A finite Lambert W matrix can have NaN singular values

Run with `PYTHONHASHSEED=3` and `SYMPY_GROUND_TYPES=python` against
SymPy 1.14.0:

```python
from sympy import LambertW, Matrix, Rational, Symbol, nan

x = Symbol('x')
a = Matrix([[1, LambertW(-1)], [x + Rational(3, 4), 1]])
assert any(v is nan for v in a.singular_values())  # wrong
```

At `x = -3/4`, the principal `LambertW(-1)` is finite and the matrix
is triangular with determinant 1. Both singular values are finite and
strictly positive. The literal mutation with shift `1/2` has the same
witness at `x = -1/2`.

On the pinned install, both inputs returned NaN at Python hash seeds 3
and 42; at seeds 0, 1, 2, 4, and 5 both returned radical expressions
instead. The seed-877 exact replay checks the valid radical pair using
its Gram trace and discriminant as polynomial identities; it does not
assume that a result is correct merely because it is free of NaNs.
The minimized sympy-Bela seed is
`tests/py/matrices/data/singular_values_lambertw_hunt4.json`.

Hash seed 3 is sufficient for the standalone script above, but is not
sufficient to make every harness invocation fail. A later worker replay
at the same hash seed returned valid radical expressions while the
standalone program still returned NaN on the unchanged pinned install.

The same failure occurs for the rank-one specialization of
`Matrix([[0, LambertW(-3)], [x, 1]])` in the seed-877 reference worker
(Python hash seed 0). At `x=0` the singular values are exactly
`sqrt(1 + Abs(LambertW(-3))**2)` and `0`, neither NaN. The worker
returned `[nan, nan]` for this symbolic input; a fresh standalone call
with the same hash seed returned the valid Gram radicals instead. To
exercise the worker's sequence, replay the zero-diagonal `LambertW(-1)`
descriptor below with literal mutations enabled:

```json
{"kind":"matrix","op":"singular_values","arg":null,"desc":["matrix",2,2,[["int",0],["fn","LambertW",["int",-1]],["sym","x"],["int",1]]],"raw_reference":true,"source":"singular_values_lambertw_hunt4.json:1","mutation":"integer-literal","grammar":"historical-mutation"}
```

Use `just fuzz-adversarial --seed 877 --keep-all --corpus <descriptor-file>`
with the same pinned reference and environment. Both Bela interfaces
passed the exact Gram certificate on both zero-diagonal descriptors.
