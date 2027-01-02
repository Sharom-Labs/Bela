# Real parameter limits need all three sign fibers

Pinned SymPy 1.14.0 raises `NotImplementedError` for
`limit(exp(-a*x), x, oo)` and `limit(x**a, x, 0, dir='+')` with a real
symbol `a`. These families have a limit on every real parameter fiber:
zero for positive `a`, one for `a=0`, and positive infinity for
negative `a`. For the second family, write the power as
`exp(a*log(x))` on the positive axis. sympy-Bela returns a Piecewise with
these three cases; the live `test_basic1` adoption checks both families
on all three sign fibers. Unrestricted complex exponents do not have
this three-way real sign partition.

Pinned `test_issue_18521` expects `NotImplementedError` for
`limit(exp((2-n)*x), x, oo)`. The guarded result is certifiable instead:
for real `n` it is `oo`, `1`, or `0` as `n` is below, equal to, or above
2. The adopted witness keeps the original call and checks all three fibers.
