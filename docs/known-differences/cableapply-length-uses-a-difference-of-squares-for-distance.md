# `Cable.apply_length` uses a difference of squares for distance

SymPy 1.14 computes the support separation as
`((x1 - x2)**2 - (y1 - y2)**2)**0.5`. Euclidean separation adds the
squares. A cable joining `(0, 0)` and `(4, 3)` cannot have length `4`:
the straight-line lower bound is `5`, independently by `4**2 + 3**2 = 25`.
Nevertheless this source accepts it, comparing against `sqrt(7)` instead:

```python
from sympy.physics.continuum_mechanics.cable import Cable
c = Cable(('A', 0, 0), ('B', 4, 3))
c.apply_length(4)
assert c.length == 4  # wrong: shorter than the support separation
```

sympy-Bela uses the sum of squares, retaining the original floating exponent,
operation order, comparison and raw length assignment. It rejects this
length with the method's documented `ValueError`. Tests pin the wrong
reference and corrected result in `verified_sympy_bugs.CABLE_CORRECTIONS`.
