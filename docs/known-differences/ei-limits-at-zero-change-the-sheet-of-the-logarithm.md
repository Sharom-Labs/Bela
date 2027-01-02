# Limits of `Ei` at zero change the sheet of the logarithm

Near zero, `Ei(z)` is `EulerGamma + log(z)` plus terms that vanish, less `I*pi`
on the negative real axis, where `Ei` is real. SymPy 1.14.0 splits the logarithm
of `c*x` into `log(c) + log(x)` also where that adds a turn: for
`limit(Ei(-x) - log(x), x, 0, '-')` it gives `EulerGamma + I*pi`. With a negative
`x`, `Ei(-x)` is real and `log(x)` has the imaginary part `pi`, so the limit is
`EulerGamma - I*pi`.

An integral with a logarithm across zero gets a wrong value from it. The
imaginary part of `integrate(log(x)*exp(-x), (x, -1, 1))` is the integral of
`pi*exp(-x)` from -1 to 0, which is `pi*(E - 1)`. SymPy has `pi*(E + 1)`.

sympy-Bela takes the leading term of the logarithm of the whole argument in the
direction of the limit. The term `I*pi` is taken off only where the argument
comes along the negative axis, and not beside it, as for `Ei((-1 + I)*x)`.
