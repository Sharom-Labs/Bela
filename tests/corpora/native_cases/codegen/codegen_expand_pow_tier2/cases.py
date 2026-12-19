"""Execute optimizations returned by the actual shared factory."""

from _native_case_types import ST, E, T

CASES = [
    (
        "ReplaceOptim.__call__",
        [ST("create_expand_pow_optimization", limit), E(expression)],
        {},
    )
    for limit, expression in (
        (3, "x**5 + x**3"),
        (3, "x**3 + sin(x)**3"),
        (3, "x**-3 + y**2"),
        (0, "x**2"),
        (-1, "x**2"),
        (2.5, "x**2 + x**3"),
        (E("n"), "x"),
        (E("n"), "x**2"),
        (None, "x**2"),
        (T("bad"), "x**2"),
    )
]
