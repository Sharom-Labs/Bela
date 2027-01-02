# Nonlinear equations of the second order that SymPy refuses

SymPy 1.14.0 has two methods for nonlinear equations of the second order: one
for `y'' = f(y)`, and one for equations without `y`. When none matches, sympy-Bela
looks for a reduction to an equation of the first order. The method has the
hint `2nd_nonlinear_reducible`, and `classify_ode` lists it only when nothing
else matches.

| Equation | Reduction | Solution |
| --- | --- | --- |
| `y*y'' = y'**2 + 1` | no `x`: `y'` as a function of `y` | `+-sqrt(sinh(C1*(C2 + x))**2)*coth(C1*(C2 + x))/C1` |
| `y*y'' = 2*y'**2 + y**2` | homogeneous in `y`: `z = y'/y` | `C2*sqrt(tan(C1 - x)**2 + 1)` |
| `x*y'' - x**2*y'**2 + y**2 + 2*y' = 0` | a scale of `x` and `y`: `y = v(log(x))/x` | `Integral(1/(2*u + C1*exp(u) + 1), (u, x*y)) = C2 + log(x)` |
| `x*(x*y + 1)*y'' + x**2*y'**2 + (4*x*y + 2)*y' + y**2 + 1 = 0` | the derivative of an equation of the first order | `(+-sqrt(2*C1*x + C2 - x**2) - 1)/x` |

Every solution is put into its equation at several points before it is
returned. A relation that can't be solved for `y` is returned as it is, with an
integral if that has no closed form.

The first reduction divides by `y'`. If every constant is a solution,
`y = C1` is in the answer too, unless the general solution contains it. Single
constants that satisfy the equation, such as `y = 0` and `y = 1` for
`y'' + y'**2 = y - y**2`, are not listed, but initial conditions that belong to
one give it.
