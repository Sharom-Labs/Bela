# Concave polygon enclosure can miss boundary crossings

SymPy 1.14.0 accepts segments and polygons based on their vertices.
That test suffices for convex outer sets, but not for concave polygons.

```python
import sympy
from sympy.geometry import Point, Polygon, Segment

assert sympy.__version__ == '1.14.0'
outer = Polygon((0, 0), (6, 0), (6, 6), (4, 6), (4, 2), (2, 2), (2, 6), (0, 6))
a, b = Point(1, 3), Point(5, 3)
segment = Segment(a, b)
triangle = Polygon(a, b, Point(1, 4))
assert outer.encloses(segment) and outer.encloses(triangle)  # incorrect
mid = (a + b) / 2
assert mid == Point(3, 3) and mid in segment and mid in triangle
assert 2 < mid.x < 4 and mid.y > 2  # the open notch is outside
assert set(outer.intersection(segment)) == {Point(2, 3), Point(4, 3)}
```

sympy-Bela requires both strict interior vertices and no intersection of the
boundaries. Starting inside, a continuous edge cannot leave the interior
without meeting the boundary. Touches also fail strict enclosure.
