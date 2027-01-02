# T's eighth power is an identity circuit

On SymPy 1.14.0, `is_scalar_matrix((T(0),)*8, 1, False)` returns `False`
and `bfs_identity_search([T(0)], 1, 8)` returns `set()`.

Independent witness:

```python
from sympy import eye, simplify, zeros
from sympy.physics.quantum.gate import T
from sympy.physics.quantum.represent import represent
m = represent(T(0), nqubits=1)**8
assert simplify(m - eye(2)) == zeros(2)
```

The gate is diagonal with entries 1 and exp(i*pi/4); its eighth power is
exactly the identity. Powers one through seven are not scalar. Thus the
single-gate breadth-first search must discover the eight-T identity at
depth eight. The source's structural trace quotient comparison misses the
unsimplified radical expression; this is not an approximation policy.

sympy-Bela's existing scalar predicate already evaluates this matrix correctly.
The shared breadth-first search preserves that mathematical correction.
`tests/py/physics/quantum/identitysearch/test_identitysearch.py::test_bfs_finds_eighth_t_power_identity`
verifies the matrix witness and genuine returned GateIdentity. The
native case and exact reference correction in `bfs_identity105.py` exercise
both transports, failing closed if the upstream result changes.
