# Normal lines of ellipses can miss the point

In SymPy 1.14, `normal_lines` can return lines that don't go through the
given point, and can leave out lines that do:

```python
from sympy import Circle, Ellipse, Point, Rational

Circle((0, 0), 2).normal_lines((1, 1))                   # the second line misses (1, 1)
Ellipse((0, 0), 3, 2).normal_lines((Rational(1, 2), 0))  # only the axis
```

SymPy solves for the coordinates of the feet separately and pairs them. It
also returns only the axis for a point on an axis. The normals of the second
ellipse at `cos(t) = 3/10` go through `(1/2, 0)` as well.

sympy-Bela computes the second coordinate of each foot from the first, and returns
all three lines for a point on an axis near the center. For a circle there is
one line. If the number of lines depends on an undecided condition, as for
`Ellipse((0, 0), x, 1).normal_lines((x + 1, 0))`, Bela raises
`NotImplementedError`.
