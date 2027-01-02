# Beam.load ignores a load's explicit zero endpoint

In SymPy 1.14.0, `Beam.apply_load` uses a truth test for `end`, so
`end=0` is treated as absent. A constant distributed load starting at `-3`
and ending at zero must turn off at zero. The pinned reference omits the
end term, so it still applies the load at `x=1`.

```python
from sympy import symbols
from sympy.physics.continuum_mechanics.beam import Beam

E, I = symbols("E I")
b = Beam(10, E, I)
b.apply_load(5, -3, 0, end=0)
print(b.load.subs(b.variable, 1))  # 5; the load should be zero here.

p = Beam(10, E, I)
p.apply_load(5, -3, -1, end=0)  # Accepted, though end is only for distributed loads.
```

The bounded load is `5*SingularityFunction(x, -3, 0) -
5*SingularityFunction(x, 0, 0)`. A point load (`order=-1`) or moment
(`order=-2`) is not a distributed load and cannot take an end coordinate.
sympy-Bela distinguishes an omitted endpoint from zero for both cases.

The Python cases in
`tests/py/physics/continuum_mechanics/test_beam_zero_load_end.py` check the
end term, load removal, and rejection of a zero endpoint for point loads
and moments. The C Beam client exercises the same rejection through the
shared operation table.
