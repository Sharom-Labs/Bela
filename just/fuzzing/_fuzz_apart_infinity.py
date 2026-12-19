"""Separate expanded signed infinities from their factored input."""

from fractions import Fraction as Q
from functools import reduce

from just.fuzzing._fuzz_extended_checks import bad, good, rational
from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_raw_boolean import INF, add, mul


def check(m, desc, result):
    match desc:
        case [
            "mul",
            ["add", ["int", shift], ["sym", "x"]],
            ["add", ["sym", "x"], ["const", direction]],
        ] if type(shift) is int and shift > 0 and direction in ("oo", "-oo"):
            x = -1 if shift > 1 else -2
            parameters = {"x": x}
            expected = INF if (direction == "oo") == (x + shift > 0) else -INF
        case [
            "mul",
            ["add", ["sym", "p"], ["sym", "k"], ["sym", "x"]],
            [
                "mul",
                ["fn", "Abs", ["fn", "sin", ["sym", "y"]]],
                ["neg", ["add", ["sym", "k"], ["const", "-oo"], ["sym", "x"]]],
            ],
        ]:
            parameters = {"p": 2, "k": -2, "x": 1, "y": "pi/2"}
            expected = INF
        case [
            "mul",
            ["add", ["sym", "p"], ["sym", "k"], ["mul", ["int", scale], ["sym", "x"]]],
            [
                "mul",
                ["fn", "Abs", ["fn", "sin", ["sym", "y"]]],
                ["neg", ["add", ["sym", "k"], ["const", "-oo"], ["sym", "x"]]],
            ],
        ] if scale in (2, 3):
            parameters = {"p": 2, "k": -2, "x": 1, "y": "pi/2"}
            expected = INF
        case [
            "mul",
            ["add", ["sym", "p"], ["mul", ["int", 3], ["sym", "k"]], ["sym", "x"]],
            [
                "mul",
                ["fn", "Abs", ["fn", "sin", ["sym", "y"]]],
                ["neg", ["add", ["sym", "k"], ["const", "-oo"], ["sym", "x"]]],
            ],
        ]:
            parameters = {"p": 8, "k": -2, "x": 1, "y": "pi/2"}
            expected = INF
        case _:
            return None
    try:
        if result == build(desc, m):
            return good()
        values = {
            build(["sym", k], m): Q(v) for k, v in parameters.items() if type(v) is int
        }
        sine = build(["fn", "Abs", ["fn", "sin", ["sym", "y"]]], m)
        fuel = 96

        def compile_tree(e):
            nonlocal fuel
            fuel -= 1
            if fuel < 0:
                raise ValueError("tree budget")
            if e in values:
                return lambda: values[e]
            if e in (m.oo, -m.oo):
                return lambda: INF if e == m.oo else -INF
            if e == sine and parameters.get("y") == "pi/2":
                return lambda: Q(1)
            if e.func in (m.Add, m.Mul, m.Pow):
                args = tuple(map(compile_tree, e.args))
                if e.func == m.Pow:
                    exponent = rational(e.exp)
                    if exponent.denominator != 1 or not 1 <= exponent <= 16:
                        raise ValueError("unsupported power")
                    return lambda: reduce(
                        mul, (args[0]() for _ in range(int(exponent)))
                    )
                operation = add if e.func == m.Add else mul
                return lambda: reduce(operation, (a() for a in args))
            value = rational(e)
            return lambda: value

        tree = compile_tree(result)
        try:
            actual = tree()
        except ValueError:
            actual = "indeterminate"
        if actual != expected:
            return bad(
                "distributed-infinite-coefficient",
                parameters=parameters,
                expected=str(expected),
                returned=str(actual),
            )
    except (TypeError, ValueError, ArithmeticError, AttributeError):
        pass
    return None


def check_affine_product(m, expr, x, result):
    """Recognize the same two-factor obligation in a public apart call."""
    if type(x) is not m.Symbol or x._assumptions_orig or x.name != "x":
        return None
    factors = m.Mul.make_args(expr)
    if len(factors) != 2:
        return None
    for direction, infinity in (("oo", m.oo), ("-oo", -m.oo)):
        if x + infinity not in factors:
            continue
        (finite,) = (term for term in factors if term != x + infinity)
        shift = finite - x
        if shift.is_Integer and 0 < shift <= 16 and finite == x + shift:
            desc = [
                "mul",
                ["add", ["int", int(shift)], ["sym", "x"]],
                ["add", ["sym", "x"], ["const", direction]],
            ]
            return check(m, desc, result)
    return None
