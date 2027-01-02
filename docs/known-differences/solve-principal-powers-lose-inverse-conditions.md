# `solve` omits range conditions when inverting principal powers

The pinned SymPy 1.14.0 result for `solve(k - sqrt(x), x)` with integer
`k` is `[k**2]`. But the principal square root of `k**2` is `Abs(k)` on
this domain, not `k`. At `k=-4` the returned candidate is `16` and leaves
the exact residual `-8`; no `x` has principal square root `-4`.

SymPy also returns `[(k**2 + 2*r)**(1/p)]` for
`solve(k**2 + 2*r - x**p, x)` with integer `k`, real `r` and positive
`p`. At `k=-2, r=-3394/1261, p=10971/12610`, the right hand side of
`x**p = k**2 + 2*r` is `-1744/1261`. Because `0<p<1`, for any nonzero
complex x the argument of the principal power is in `(-p*pi, p*pi]` and
cannot reach the negative real axis. At `x=0` the power is zero. Thus on
this valid parameter fiber the equation again has no root.

sympy-Bela keeps these generic answers in `solve`, which is used most to rearrange
formulas and returns a list that can't carry a condition. `solveset` states
the condition. `solve` gives no answer when the assumptions or the numbers
settle that the right hand side is never a value of the root or inverse
function: `sqrt(x) - n` with negative `n`, or `asin(x) - 2`. Solvers that call
`solve` internally and build on the root, such as `dsolve`, still decline an
isolated power whose branch isn't established.

Regression: `tests/py/guards/test_solve_principal_power.py`. The archived
original and minimized witnesses are under
`tests/py/fuzz/document_seeds/fuzz-117-principal-power.json` (seeds 80:291
and 153:246).
