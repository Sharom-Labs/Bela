# Modulus of a geometric coefficient ratio at infinity

sympy-Bela finds the three radii of this rational generating function:

```python
from sympy_bela.sympy import limit, oo, roots, simplify, symbols
from sympy_bela.sympy.series.formal import rational_algorithm

c, m, n, z = symbols('c m n z')
polynomial = c**3 + 2*c**2 + c + 1
f = (2*z**3 + (3*c + 2)*z**2) / (3*z**2 + (6*c + 4)*z + 3*c**2 + 4*c + 1)
a, _, _ = rational_algorithm(f, z, n, full=True)
ratio = abs(simplify(a.subs(n, m) / a.subs(n, m + 1)))
for root in roots(polynomial, c):
    print(limit(ratio.subs(c, root), m, oo).evalf(10, chop=True))
```

The denominator factors as `3*(z + c + 1)*(z + c + 1/3)`. Neither pole
is canceled for a root of the cubic. The coefficient from the nearer
pole therefore dominates, and the absolute ratio tends to the distance
from zero to that pole. This gives about `0.7548776662` for the real root
and `0.7741084921` for each of the two complex roots. SymPy 1.14.0 instead
returns zero for the real root and reports a sign-dependent limit for
the complex roots.

Bela compares growth moduli with certified bounds. It does not choose
between terms with indistinguishable moduli; their phases can interfere
and prevent a limit. The returned value in the supported case is an exact
expression, not the numerical enclosure used to order growth rates.
