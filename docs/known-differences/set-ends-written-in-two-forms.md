# Set ends that are the same number in two forms

SymPy 1.14.0 compares the ends of intervals by their form. `1 + sqrt(2)` and
`sqrt(3 + 2*sqrt(2))` are the same number, but

```python
Union(Interval.Ropen(0, sqrt(3 + 2*sqrt(2))), Interval.Lopen(1 + sqrt(2), 5))
```

becomes an interval that contains the missing point. In the same way,
`Interval(0, 1) - Interval(0, Float(0))` still contains `0`.

sympy-Bela decides whether the two ends are equal. If it can't, the union stays as
it is.
