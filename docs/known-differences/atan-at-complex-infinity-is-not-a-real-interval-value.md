# `atan(zoo)` is not a real interval value

Pinned SymPy 1.14.0 rewrites `atan(zoo)` to `AccumBounds(-pi/2, pi/2)`.
There is no single scalar value at directionless infinity: on the positive
and negative real axes, `atan(t)` tends to `pi/2` and `-pi/2`, respectively.
The interval is not a scalar result. sympy-Bela holds `atan(zoo)` unevaluated;
upstream SymPy PR 28361 also holds it.

In the historical `together` descriptor, choosing `m = 11` and
`r = y = z = 0` makes the coefficient of `atan(zoo)` exactly one and
leaves every other summand finite (`sin(1)` is nonzero). Thus the two real
approaches to infinity still differ by `pi` after applying `together`.
The hunt reports these rows outside the scalar domain, not as confirmed
wrong finite values. The original fixture and its surrounding expression
are in `tests/py/fuzz/functions/data/fuzz_backlog_atan_master.json`.
