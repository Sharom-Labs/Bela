# `series` denests a principal square root inside an exponent

With unrestricted `y`, SymPy 1.14.0 computes the following series as if
`sqrt(y**2)` were `y`:

```python
from sympy import Rational, acosh, log, series, sqrt, symbols
x, y = symbols('x y')
f = (log(-Rational(7, 3)) + x/6)**acosh(sqrt(y**2))
s = series(f, x, 1, 2)
```

At `y=-1`, the true exponent is `acosh(1)=0`. Near `x=1` the base is
nonzero, so the entire analytic germ is 1. The reference instead uses
`acosh(-1)=I*pi`. Its constant coefficient is `B**(I*pi)` with
`B=log(-7/3)+1/6`. Since `Im(B)=pi>0`, its modulus is
`exp(-pi*arg(B))<1`; in particular the coefficient is not 1.

Strict sympy-Bela retains the pinned reference output. The correctness path
refuses this unsafe exponent normalization instead of returning a Taylor
series on the wrong branch. Specializing the exponent first avoids the
ambiguous square root; proved positive and negative symbol controls still
expand. Seed 120:92 and its minimum are pinned in
`tests/py/fuzz/document_seeds/fuzz-122-series-principal-exponent.json`.
