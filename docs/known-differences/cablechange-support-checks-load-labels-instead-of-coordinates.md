# `Cable.change_support` checks load labels instead of coordinates

The source loops over `self._loads_position` (dictionary keys), then treats
`l[0]` as an x coordinate. With a normal string load label this compares a
character to a symbolic integer, raising `TypeError` even for a valid move:

```python
from sympy.physics.continuum_mechanics.cable import Cable
c = Cable(('A', 0, 10), ('B', 10, 10))
c.apply_load(-1, ('P', 5, 5, 9, 270))
c.change_support('B', ('C', 8, 10))  # TypeError: str >= Integer
```

Independently, the load's x coordinate satisfies `0 < 5 < 8`, so it is still
between the proposed supports. sympy-Bela iterates the mapping's **values**,
retaining the source's strict endpoint comparisons and diagnostics. This
also rejects a genuinely out-of-range move before mutating supports. Exact
reviewed wrong/correct outcomes are pinned in `CABLE_CORRECTIONS`; ordinary
no-point-load behavior is compared directly against live SymPy.
