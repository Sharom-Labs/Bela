# `is_monotonic` ignores jumps and corners

SymPy 1.14.0 decides `is_monotonic`, `is_increasing`, and `is_decreasing` with the
sign or the zeros of the derivative alone. So `is_monotonic(sqrt(x**2), S.Reals)`,
`is_monotonic(acot(x), S.Reals)`, and
`is_increasing(Piecewise((x, x < 0), (x - 5, True)), S.Reals)` are `True`.

sympy-Bela finds the points where the function or its derivative can jump, tests the
derivative between them, and compares the one-sided limits with the value at each.
The answer is `None` if these points, a sign, or a limit can't be found.
