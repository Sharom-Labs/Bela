# `nsimplify` erases components beyond the requested tolerance

With pinned SymPy 1.14.0, `nsimplify(Float('1e-40', 70),
rational=False, tolerance=1e-45)` returns `0`. Adding that component
as an imaginary part of `1` produces `1` instead. The exact binary
float's magnitude is approximately `1e-40`, so the absolute error is
about 100,000 times the requested tolerance. At `1 + I*Float('1e-100',
70)` with tolerance `1e-105`, pinned SymPy raises `AssertionError` in
PSLQ when the fixed-point tolerance rounds down to zero.

The heuristic evaluates and chops at 30 digits before attempting
recognition. sympy-Bela declines recognition when the explicit positive
tolerance is tighter than the working precision, preserving the
input. This does not change explicit rational conversion.

The pinned black-box witness is in
[`test_nsimplify_tolerance.py`](../../tests/py/simplify/simplify/test_nsimplify_tolerance.py);
[`sympy_adoptions.py`](../../just/reference/sympy_adoptions.py) adds the
corrected bound to the upstream `test_nsimplify` dialect guard. The
hunt replay also verifies the absolute error using Arb after extracting
the exact binary floats, without relying on either engine's `evalf`.
