# `dsolve` uses a real-chart hypergeometric primitive as an unrestricted complex solution

For `y' = x*(y**2 - 1)**(2/3)` (Abbasi row 1617), SymPy 1.14.0
returns the relation below and sympy-Bela compatibility prints it byte-exactly.
The primitive has a phase appropriate to the real `|y| < 1` chart, but the
returned equality states no domain restriction. At a regular complex
point the principal slope requires the opposite phase.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
q = s.Rational(2, 3)
primitive = y*s.exp(-s.I*s.pi*q)*s.hyper((s.S.Half, q), (s.Rational(3, 2),), y**2)
assert s.dsolve(y.diff(x) - x*(y**2 - 1)**q, y) == s.Eq(
    primitive, s.Symbol("C1") + x**2/2
)
```

Fix `x=1`, `y0=(1-I)/4`, and `C1=primitive(y0)-1/2` so that the
returned relation passes through the point exactly, with no approximate
root search. Inside `|y**2| < 1`, the ratio `(1/2)_n/(3/2)_n=1/(2*n+1)`
in the defining series gives
`primitive'(y)=exp(-2*I*pi/3)*(1-y**2)**(-2/3)`. This derivative is
nonzero at `y0`; hence the implicit curve has slope
`exp(2*I*pi/3)*(1-y0**2)**(2/3)`. The ODE instead requires
`exp(-2*I*pi/3)*(1-y0**2)**(2/3)`, because `1-y0**2=1+I/8` has positive
argument and `y0**2-1` has argument lower by `pi`.

The exact residual is `I*sqrt(3)*(1+I/8)**(2/3)`. This independent
Arb/Acb evaluation of the two principal powers confirms the imaginary
part is greater than 1.73:

```python
from flint import acb, arb, ctx  # python-flint==0.9.0

with ctx.workprec(192):
    i = acb(0, 1)
    y0 = (1 - i)/4
    a = 1 - y0*y0
    assert abs(y0*y0).upper() < 1 and a.imag > 0
    q = arb(2)/3
    actual = (i*arb.pi()*q + a.log()*q).exp()
    required = ((-a).log()*q).exp()
    assert (actual - required).imag.lower() > arb("1.73")
```
