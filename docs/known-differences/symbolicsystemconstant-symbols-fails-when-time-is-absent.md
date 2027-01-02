# `SymbolicSystem.constant_symbols` fails when time is absent

Pinned SymPy 1.14:

```python
from sympy import Symbol
from sympy.physics.mechanics import SymbolicSystem
s = SymbolicSystem([Symbol('x')], [Symbol('a')])
s.constant_symbols()  # KeyError: t; correct result is (a,)
```

The equation's free-symbol set is exactly `{a}`. The source unconditionally
calls `constants.remove(dynamicsymbols._t)`, although an autonomous equation
need not mention time. The same failure occurs for an implicit identity mass
matrix and an entirely constant-zero right-hand side (whose result is `()`).
sympy-Bela discards time if present and otherwise leaves the set alone. This does
not change the existing time-dependent case or hide invalid/unhashable time
objects. The independent witnesses and exact unchanged wrong reference
outcomes are pinned in `SYMSYS_CONSTANT_CORRECTIONS` in
`tests/py/support/verified_sympy_bugs.py` and tested by
`tests/py/physics/mechanics/system/test_mechanics_systems.py::test_constant_symbols_without_time`. The existing guarded upstream
assertions do not exercise these witnesses, so no `TEST_EDITS` are needed.
Remove the reviewed corrections when the pinned SymPy fixes this case.

Number allocated after merging `gated`; its highest number was 17.
