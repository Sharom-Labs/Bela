# Chebyshev T applies integer parity to an unrestricted order

Pinned SymPy 1.14.0 constructs `chebyshevt(y, -Rational(3, 2))` as
`(-1)**y * chebyshevt(y, Rational(3, 2))` even when `y` is unrestricted.
At `y = 1/2`, the principal half-angle identity gives
`T_(1/2)(z) = sqrt((1+z)/2)`. The original therefore has value `I/2`,
whereas the reflected expression gives `I*sqrt(5)/2`.

```python
from sympy import Symbol, Rational, S, chebyshevt

y = Symbol('y')
f = chebyshevt(y, -Rational(3, 2))
print(f.subs(y, S.Half).evalf())  # 1.11803398874989*I; should be I/2
```

The seed-877 `factor` replay also reaches the defect in historical case
197 and its mutation. With `x=1`, `k=-1`, `n=-1`, the unreachable
Piecewise arm drops out, the order is `1/2`, and the argument is `-3/2`.
The parity identity remains valid when the order is known to be integer.
The minimized replay seed is
`tests/py/functions/data/chebyshevt_reflection_hunt4.json`.

The same parity rewrite survives symbolic `evalf(50)` for
`chebyshevt(x-5, acot(5-x))`, and for order `x-3` in its place.
At `x=15/2`, let `t=atan(2/5)`, so `0<t<1/2`. The original
`T_n(-t)` is real. The reflected answer multiplies `T_n(t)` by
`(-1)**n`, purely imaginary for `n=5/2` and `9/2`. The factor
`T_n(t)` is nonzero: `acos(t)` lies strictly between `pi/3` and `pi/2`,
and neither scaled interval contains a zero of cosine. Both sympy-Bela
interfaces retain the original branch.

The endpoint mutation `chebyshevt(y, -1)` also fails: SymPy 1.14
returns `(-1)**y`. At `y = 1/2`, this is `I`, but the principal
half-angle formula gives `sqrt((1-1)/2) = 0`. Both Bela interfaces
retain `chebyshevt(y, -1)`.

The suite guard now checks that the original symbolic `T_n(-x)` stays held,
that substituting `n=1/2, x=1` gives zero, and that integer orders still
satisfy parity. The two doctest calls keep their inputs and now expect the
held expressions for unrestricted `n`.
