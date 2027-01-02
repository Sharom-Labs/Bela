# Images of integers in half-lines and among real numbers

Verified against unmodified SymPy **1.14.0**:

```python
from sympy import I, ImageSet, Interval, Lambda, S, Symbol, oo, sqrt
n = Symbol('n')
threes = ImageSet(Lambda(n, 3*n), S.Integers)
threes.intersect(Interval.open(0, oo))    # EmptySet
threes.intersect(Interval(0, oo))         # {0}
ImageSet(Lambda(n, 2*n + 1), S.Integers).intersect(Interval.open(-oo, 0))
# {0}
```

The first set has the elements 3, 6, 9, and so on, and 0 belongs to neither
the odd numbers nor the last interval. SymPy inverts the map at both ends of
the interval. If a result is not a real number, as for an infinite end, it
intersects the zeros of the map with the interval instead.

sympy-Bela pulls the interval back to the parameter:

| Image of the integers | Interval | Bela |
| --- | --- | --- |
| `3*n` | `Interval.open(0, oo)` | `ImageSet(Lambda(n, 3*n + 3), Range(0, oo, 1))` |
| `log(n)` | `Interval.open(0, oo)` | `ImageSet(Lambda(n, log(n)), Range(2, oo, 1))` |
| `b*n` with real `b` | `Interval.open(0, oo)` | an unevaluated `Intersection`: the sign of `b` decides |

Related answers that also differ:

- The equation `n + I = m` has no integer solutions, but SymPy's
  `diophantine` ignores the imaginary unit, so that `n + I` for integers `n`
  and the integers have common elements.
- `ImageSet(Lambda(n, sqrt(n)), S.Integers).contains(2*sqrt(3)*I)` is true, by
  `n = -12`. SymPy answers false.
- A part with more than 10,000 elements stays an `ImageSet` over a `Range`.
  SymPy lists its elements in a `FiniteSet`.

SymPy's own `test_solve_abs` depends on this. It compares the real solutions
of `sin(Abs(x)) = 1`, which are `pi/2 + 2*n*pi` and `-pi/2 - 2*n*pi` for
`n >= 0`, with a set that has only the first half of them. The comparison
replaces the bound symbol in both sets, and with a symbol that isn't known to be
real, both become `{0}`, which isn't a solution at all. Bela gives

```python
Union(ImageSet(Lambda(n, -2*n*pi - pi/2), Range(0, oo, 1)),
      ImageSet(Lambda(n, 2*n*pi + pi/2), Range(0, oo, 1)))
```

Regression: `tests/py/sets/test_image_set_intersections.py`.
