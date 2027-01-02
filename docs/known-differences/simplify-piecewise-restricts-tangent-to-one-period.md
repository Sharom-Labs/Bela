# `simplify` restricts Piecewise tangent inequalities to one period

SymPy 1.14.0 simplifies `Piecewise((0, tan(x) >= 0), (x, True))` using
`0 <= x < pi/2` in place of the first predicate. At `x=-3*pi/4` the
principal-interval inequality is false, but `tan(-3*pi/4)=tan(pi/4)=1`.
The original value is zero and the simplified value is `-3*pi/4`.

```python
from sympy import Ge, Piecewise, Symbol, simplify, tan

x = Symbol('x')
simplify(Piecewise((0, Ge(tan(x), 0)), (x, True)))
```

In seed 164 case 298, the threshold is `pi`, the first value is `5*y/3`,
and the default is `Abs(x)`, with the same additive term on both sides.
Take `x=atan(4)-pi`, `y=3`, `k=0`, `z=1`. By periodicity,
`tan(x)=4>pi`, so the first branch applies. The result is `17`;
selecting the fallback gives `12+pi-atan(4)<16`. The discrepancy requires
neither an approximate sample nor a choice of branch at a pole.

Strict sympy-Bela retains the pinned reference simplification. On correctness
paths, simplification leaves the input unchanged when a Piecewise guard
contains an ordered tangent comparison. Preserving the predicate retains
all periods and does not extend its domain to poles. The full and compact
witnesses are in `tests/py/fuzz/document_seeds/fuzz-102-periodic-piecewise.json`.
