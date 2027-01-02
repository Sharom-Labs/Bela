# `atan2` at negative infinity loses the zero branch

SymPy 1.14 rewrites `atan2(y, -oo)` for an unrestricted symbol `y` to
`2*pi*Heaviside(re(y)) - pi`. This is already wrong at the finite real
value `y = 0`: the rewrite gives zero, but the principal angle on the
negative horizontal axis is `pi`. Evaluating `atan2(0, -oo)` directly
also gives `pi`. sympy-Bela leaves the symbolic call unevaluated when it
can't establish the branch.
