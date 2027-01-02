# The integral of powers that cancel divides by zero

SymPy 1.14.0 returns
`Piecewise((a**x*b**x/(log(a) + log(b)), Ne(a, 1/b)), (b**x*(1/b)**x/(log(1/b) + log(b)), True))`
for `integrate(a**x*b**x, x)`. The second case divides by `log(1/b) + log(b)`, which
is 0 unless `b` is a negative number, so at `a = 1/2`, `b = 2` the result is `zoo`.

sympy-Bela adds the case where that sum is 0: the integrand is constant there, and the
integral is `x`.
