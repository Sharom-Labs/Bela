# Oscillating unit-circle limit loses correlation

SymPy 1.14.0 returns `AccumBounds(0, 2)` for
`limit(sin(1/x)**2 + cos(1/x)**2, x, 0, dir=d)` for `d` equal to `+`, `-`,
or `+-`. It also returns that interval for
`limit(sin(x)**2 + cos(x)**2, x, oo)`.

All four limits equal **1**: the exact identity holds at every point of the
punctured domain. Neither `0` nor `2` is a cluster value. The separate
oscillations are correlated, so adding their individual bounds does not
establish nonconvergence. sympy-Bela had the same failure. It now checks the
identity before dispatch for matching Laurent-polynomial phases; distinct
phases are not rewritten.

The seed-1843 hard replay also verifies the same bug on transformed phases.
For example, with `x = Symbol('x')` on SymPy 1.14.0,
`limit(sin(4/x-5)**2 + cos(4/x-5)**2, x, 0, dir='+')` returns
`AccumBounds(0, 2)`; Bela and the exact identity both give `1`. These
are instances of the same correlation error, not separate root causes.
