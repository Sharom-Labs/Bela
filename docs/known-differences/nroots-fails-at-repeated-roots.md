# `nroots` fails at repeated roots

SymPy 1.14.0 finds the roots of a polynomial numerically with an iteration that
converges slowly, or not at all, to a repeated root. `nroots(x**7)`,
`nroots((x - 1)**3)`, and `nroots((x**2 - 2)**2)` raise `NoConvergence`.

sympy-Bela finds the simple roots of the square-free parts of a polynomial with exact
coefficients, and repeats each by its multiplicity, so `nroots(x**7)` is seven
zeros. A root at zero is also exact for inexact coefficients. `NoConvergence` is
still raised if `maxsteps` is too small for the simple roots.
