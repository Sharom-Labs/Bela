# Convex polygon distance can miss the closest edge

For these disjoint convex polygons, SymPy 1.14 returns `sqrt(29)`:

```python
from sympy import Polygon

p = Polygon((0, 0), (3, 0), (4, 1))
q = Polygon((9, -1), (12, 7), (14, 1))
p.distance(q)
```

The supporting lines with normal `(8, -3)` have values 29 on `p` and 75
on `q`. Thus every point of `p` is at least `46/sqrt(73)` away from every
point of `q`. The orthogonal projection of `(4, 1)` onto the edge from
`(9, -1)` to `(12, 7)` lies at parameter `1/73` inside that edge, so it
attains this lower bound. The squared distance is `2116/73`, strictly
less than 29.

The rotating-calipers implementation advances both polygons together and
can miss the minimizing vertex-edge pair. sympy-Bela checks the two possible
vertex-to-edge directions exactly for convex polygons with rational
coordinates and nonintersecting boundaries. Other inputs retain the
compatibility path.
