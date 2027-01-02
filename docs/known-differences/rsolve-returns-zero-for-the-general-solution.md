# `rsolve` returns 0 as a general solution

SymPy 1.14.0 returns 0 for `rsolve((n + 1)*f(n + 1) - (n + 3)*f(n), f(n))`. The
solutions are `C0*(n + 1)*(n + 2)`. `rsolve_poly` does this for some recurrences
whose polynomial solutions have a higher degree than the order of the recurrence.
SymPy also returns 0 when it finds no solution but 0, as for
`f(n + 2) - f(n + 1) - n*f(n)`, which has other solutions.

SymPy asks its linear solver for the constants, and takes the empty answer to
equations without a condition for an unsolvable system.

sympy-Bela keeps these constants free. `rsolve` returns `None` when it finds nothing but
0 and no initial values are given.
