"""Exact generic RREF of a small matrix with one rational parameter."""

from just.fuzzing._fuzz_extended_checks import good, rational
from just.fuzzing._fuzz_gen import build


def check(m, desc, result):
    match desc:
        case [
            "matrix",
            3,
            3,
            [
                ["int", 1],
                ["div", ["sym", "r"], ["sym", "z"]],
                ["int", k],
                ["int", 0],
                ["int", 0],
                ["int", 0],
                ["div", ["int", -1], ["int", 2]],
                ["int", 1],
                ["fn", "log", ["int", 1]],
            ],
        ] if type(k) is int and k:
            pass
        case _:
            return None
    try:
        b, pivots = result
        if not isinstance(b, m.MatrixBase) or b.shape != (3, 3):
            return None
        if tuple(map(rational, pivots)) != (0, 1):
            return None
        for (i, j), value in {
            (0, 0): 1,
            (0, 1): 0,
            (1, 0): 0,
            (1, 1): 1,
            (2, 0): 0,
            (2, 1): 0,
            (2, 2): 0,
        }.items():
            if rational(b[i, j]) != value:
                return None
        r, z = (build(["sym", name], m) for name in ("r", "z"))
        # For pivot-row tails a,b, the two original rows require
        # a + (r/z)*b = k and -a/2 + b = 0. Thus a=2*b and
        # (2+r/z)*b=k. Clearing the input denominator z gives
        # (2*z+r)*b=k*z. The same generic chart excludes z=0 and
        # 2*z+r=0 for each accepted representation.
        for i, numerator in enumerate((2 * k, k)):
            rational_chart = m.Rational(numerator, 2) / (1 + r / (2 * z))
            unscaled_chart = numerator / (2 + r / z)
            cleared_chart = numerator * z / (2 * z + r)
            if b[i, 2] not in (rational_chart, unscaled_chart, cleared_chart):
                return None
        return good()
    except (ValueError, TypeError, AttributeError, ArithmeticError):
        return None
