# `Liouville_Integral` binds a constant to the unknown solution

Replay seed: `tests/py/fuzz/document_seeds/dsolve-liouville-integral-leaks-anchor-into-constant.json`.

For `y''+2*y'**2/y=0`, `y(1)=y'(1)=1`, SymPy 1.14.0's
`Liouville_Integral` return evaluates to the implicit relation
`y**3/3-y**2*(x-1)-1/3=0`. At `(1,1)` the relation holds and the
implicit slope is 1, but implicit differentiation gives `y''=2`, so the
original residual is 4. The coefficient of the x-primitive must be
`y(1)**2`, not `y(x)**2`. For `y''-y'**2/y+y'/x=0`,
`y(1)=2, y'(1)=1`, the same leakage occurs with the reciprocal factor.

In `sympy-correct` and native mode, the anchored integral instead holds the multiplier constant, using
only the supplied data. Tests independently differentiate the returned
relations twice, check the data, and enclose the pinned residual using
Arb. The default `sympy-strict` held hint preserves the pinned return. See `tests/py/solvers/ode/test_liouville_anchor.py`. The eager
cubic chart keeps the pinned principal cube root.
