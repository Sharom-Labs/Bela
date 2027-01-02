# `dsolve` drops the sign restriction when inverting a principal square root

Abbasi October 2025 report rows 11929, 11944 and 11978 (Kamke). In
SymPy 1.14.0, each explicit answer squares a real expression that was
obtained by isolating a principal square root. It reports no condition
that expression must be nonnegative. At the points below all radicands
are positive and all terms in the original ODE are regular, but direct
substitution gives the listed nonzero residual. The displayed families
can be valid on restricted charts, not as unrestricted expressions.
sympy-Bela compatibility returns the same printed form and `srepr` on these
rows.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
C1 = s.Symbol("C1")
dy = y.diff(x)
cases = [
    (dy - x**2*(s.sqrt(x**3 - 6*y) + s.Rational(1, 2)), 1, 0, -2),
    (dy - x**2/2 - s.sqrt(x**3 - 6*y)/(x + 1), 0, 1, -6),
    (dy - (x + 1)/2 - s.sqrt((x + 1)**2 - 4*y)/(x + 1), 0, 1, -4),
]
for ode, point, constant, expected in cases:
    rhs = s.dsolve(ode, y).rhs.subs(C1, constant)
    residual = ode.xreplace({y: rhs, dy: rhs.diff(x)}).subs(x, point)
    assert residual.simplify() == expected
```
