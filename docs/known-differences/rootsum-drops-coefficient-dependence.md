# RootSum differentiation can drop dependence on polynomial coefficients

When a polynomial coefficient varies, its roots can move even if the
function being summed does not explicitly depend on that parameter. For
example, `RootSum(z**2 - a, Lambda(z, exp(z)), z, auto=False)` sums to
`exp(sqrt(a)) + exp(-sqrt(a))`. Its Taylor series in `a` begins `2 + a`,
so its derivative at `a = 0` is 1, not 0.

Differentiating only the summand, as SymPy 1.14 does here, loses that
contribution. sympy-Bela retains an unevaluated derivative when the polynomial
coefficients depend on the differentiation variable. This does not require
assuming that the roots are simple, and does not introduce poles at root
collisions. When the polynomial is independent of the variable, Bela
continues to differentiate the summand.
