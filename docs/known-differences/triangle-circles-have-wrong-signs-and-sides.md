# Circles of triangles have wrong signs and sides

For a triangle with clockwise vertices, SymPy 1.14 returns a negative
inradius and negative exradii:

```python
from sympy import Triangle

t = Triangle((0, 0), (0, 2), (6, 0))
t.inradius  # negative
```

`excenters` also gives points that aren't centers of the excircles, listed
under other sides than in `exradii`. Of three collinear vertices,
`Triangle((0, 0), (3, 0), (1, 0))` returns the segment from `(0, 0)` to
`(1, 0)`.

In sympy-Bela the radii are positive, `excenters[side]` is the center of the circle
with radius `exradii[side]`, and collinear vertices give the segment that
contains all of them. `area` keeps its sign. Angles whose sides don't meet, as
in `Triangle(asa=(90, 1, 90))`, raise `GeometryError`.
