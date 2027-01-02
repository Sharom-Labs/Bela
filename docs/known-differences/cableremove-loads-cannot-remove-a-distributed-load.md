# `Cable.remove_loads` cannot remove a distributed load

The distributed-load branch checks membership under `'distributed'`, then
attempts to pop from the misspelled key `'disrtibuted'`. A public operation
and its inverse provide an exact witness, with no branch convention involved:

```python
from sympy.physics.continuum_mechanics.cable import Cable
c = Cable(('A', 0, 0), ('B', 4, 3))
c.apply_load(0, ('w', 9))
c.remove_loads('w')  # KeyError: 'disrtibuted'
```

The load remains present after the error. sympy-Bela pops from the same
`'distributed'` mapping used by `apply_load` and the membership check, so
the load is removed. Missing-load diagnostics and point-load removal retain
the source behavior. Exact reviewed outcomes are pinned in
`verified_sympy_bugs.CABLE_CORRECTIONS`; existing adopted SymPy cable tests
only remove point loads, so no `TEST_EDITS` are needed for these witnesses.
