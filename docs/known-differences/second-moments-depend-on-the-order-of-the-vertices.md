# Second moments of area depend on the order of the vertices

Verified on SymPy 1.14.0:

```python
from sympy import Point, Polygon, Rational

corners = [(0, 0), (4, 0), (4, 4), (0, 4)]
assert Polygon(*corners).second_moment_of_area() == (Rational(64, 3), Rational(64, 3), 0)
clockwise = Polygon(*corners[::-1])
assert clockwise.second_moment_of_area() == (-Rational(64, 3), -Rational(64, 3), 0)
assert clockwise.section_modulus()[0] < 0
```

The integral of `y**2` over a region is positive and has no orientation. Here
the moments and the section moduli are the same for both orders.

Regression: `tests/py/guards/test_sympy_suite.py::test_still_passes`.
