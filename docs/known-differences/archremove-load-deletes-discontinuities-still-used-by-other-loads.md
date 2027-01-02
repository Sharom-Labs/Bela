# `Arch.remove_load` deletes discontinuities still used by other loads

Two valid loads can share a start coordinate: `apply_load` accumulates both
contributions in the same load/moment expressions. However, `remove_load`
unconditionally removes that coordinate from its discontinuity set. Removing
the first load therefore loses the second's coordinate, and removing the
second raises `KeyError` after already popping its label from `_loads_applied`:

```python
from sympy.physics.continuum_mechanics.arch import Arch
a = Arch((0, 0), (10, 0), crown_x=5, crown_y=5)
a.apply_load(-1, 'C', 2, 15, angle=90)
a.apply_load(-1, 'D', 2, 10, angle=90)
a.remove_load('C')
a.remove_load('D')  # KeyError: 2; D remains in _conc_loads but not _loads_applied
```

The distributed case similarly fails with two loads starting at `3`.
Independently, coincident forces superpose (`15 + 10 = 25`), and removing
`15` must leave the `10` contribution at that coordinate until it too is
removed. sympy-Bela retains each x/y discontinuity while another corresponding
concentrated/distributed load still uses it, then removes it with the final
load. Tests verify both label removal and that the final load/moment expressions
simplify to zero. Exact wrong reference errors are pinned in
`verified_sympy_bugs.ARCH_CORRECTIONS`. Source witnesses are in
`target/a46/witness.log`; unrelated unique-coordinate behavior is compared
against live SymPy. No adopted source test edits are needed.
