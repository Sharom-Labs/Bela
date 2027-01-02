# `Series.doit` drops state-space components after the second

In SymPy 1.14, the state-space branch of `Series.doit` returns from inside its
component loop. A cascade of three or more systems silently ignores the third
and later systems. A singleton skips the loop, falls through to the
transfer-function branch and raises `AttributeError` for `StateSpace.num`.

Independent counterexample: let `ss = StateSpace([[-1]], [[1]], [[1]], [[0]])`
(with matrices, not raw lists). It represents `1/(s+1)`. `Series(ss, ss, ss).doit()`
has only two states and represents `1/(s+1)**2`, not the required cube.
`Series(ss).doit()` should return the one-state realization, not fail.

sympy-Bela moves the return after the loop and returns the realized singleton.
Tests check one through four components against explicit successive state-space
multiplication, state counts, and the independent rational transfer function
`1/(s+1)**n`. The C client checks the explicit 3-by-3 cascade matrix and singleton.
The existing core's deliberate reproduction is removed. Two existing live
reference outcomes are pinned by digest in `CONTROL_SERIES_CORRECTIONS` in
`tests/py/support/verified_sympy_bugs.py`; reference drift fails closed. No
upstream test edits are needed, so `TEST_EDITS` has no new entry.
