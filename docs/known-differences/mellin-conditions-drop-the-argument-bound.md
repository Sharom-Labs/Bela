# Conditions of definite integrals drop the bound on an argument

SymPy 1.14.0 simplifies the conditions of a Mellin transform with the rule
`Abs(arg(p**2/2 + 1)) < pi & Ne(Abs(arg(p**2/2 + 1)), pi)` to `True`. That
holds for a real `p`, but the pattern matches any expression, since every
number is `p**2/2 + 1` for some complex `p`.

With an unrestricted `y`, `integrate(1/(1 + y*x**2), (x, 0, oo))` is
`pi/(2*sqrt(y))` exactly when `Abs(arg(y)) < pi`: at `y = -1` the integrand has
a pole at `x = 1`. The rule loses that bound.

Integrals of `x**y*...` from 0 to 1 also come without their condition. The
moment of the beta distribution, `gamma(a + b)*gamma(a + y)/(gamma(a)*gamma(a +
b + y))`, needs `re(y) > -a`.

sympy-Bela replaces the pair by its first member.

The substitution `t = x**b` in the same algorithm gives the factor
`1/Abs(b)`, which needs a real `b`. `integrate(1/(x**y + 1), (x, 0, oo))` at
`y = 2 + I` is `1.159 - 0.339*I`, not `1.188 + 0.215*I`. Bela adds
`Eq(im(y), 0)` to the condition.
