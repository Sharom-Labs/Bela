# Monotonic functions with a flat point

In SymPy 1.14.0, `is_monotonic(x**3, S.Reals)` and
`is_monotonic(x**2, Interval(0, 1))` are `False`, because the derivative has a
zero in the interval. A function turns only where the derivative changes its
sign, so sympy-Bela gives `True` for both, and `None` if it can't find the sign.
