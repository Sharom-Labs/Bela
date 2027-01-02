# Equations of the first order that SymPy refuses

When the methods of SymPy 1.14.0 for an equation of the first order find
nothing, give only a power series, or take very long, sympy-Bela tries these:

| Equation | Reason | Solution |
| --- | --- | --- |
| `2*exp(2*x - 2*y)*y' - exp(2*x - 2*y) + 4*y'**2 = 0` | the same after a move by `(1, 1)` | `log(+-sqrt(2)*sqrt(C1*(2*C1 + exp(x))))` |
| `(x**2 + y**2)*(x + y*y') + x*y' - y = 0` | the same after a rotation | `x**2/2 + y**2/2 + atan(y/x) = C1` |
| `(x*y' - y)**2 = y'**2 + 1` | `y'` is constant along each solution | `C1*x +- sqrt(C1**2 + 1)`, and the envelope `+-sqrt(1 - x**2)` |
| `x*(1 - y'**2)*y = (x**2 - y**2 - a**2)*y'` | the same with `x**2` and `y**2` as coordinates | `+-sqrt(C1*(C1*x**2 - a**2 + x**2)/(C1 + 1))` and four lines |
| `(x**2*y**2 + x)*y' - x*y**2 + y = 0` | an integrating factor `x**m*y**n` | `C1/2 + log(x)/2 +- sqrt(...)/(2*x)`, `0` |
| `y' = 1 + log(x)*((y - x)**4 - 1)` | separable in `y - x` | a relation, and `x + 1`, `x - 1`, `x + I`, `x - I` |
| `y' = y**2 + a*tan(b*x)**m*(x*y + 1)` | the factor of `a` gives the solution `-1/x` | the general solution with integrals, and `-1/x` |

They need no hint. An answer of the other methods keeps its form, unless they
need so much work that these come first; if these find nothing, the others go
on. The series is still there with `hint="1st_power_series"`.

Each solution is put into its equation at several points before it is returned.
The methods divide by a function that is zero on some curves. These curves, and
the envelopes of straight lines, are in the answer when they are solutions. A
relation that can't be solved for `y` is returned as it is, with an integral if
that has no closed form.
