"""Additional independent witnesses for release benchmark results."""

import ast
import math
from decimal import Decimal
from fractions import Fraction

from just.benchmarks.speed_math import expression, judge


class NoWitness(ValueError):
    pass


ZERO = (Fraction(0), Fraction(0))
ONE = (Fraction(1), Fraction(1))
UNARY = (ast.UAdd, ast.USub)


def add(a, b):
    return a[0] + b[0], a[1] + b[1]


def neg(a):
    return -a[1], -a[0]


def mul(a, b):
    products = tuple(x * y for x in a for y in b)
    return min(products), max(products)


def literal(node, text, *, printed):
    if type(node.value) is int:
        n = Fraction(node.value)
        return n, n
    value = node.value
    if type(value) is not float or not math.isfinite(value):
        raise NoWitness
    decimal = Decimal(ast.get_source_segment(text, node).replace("_", ""))
    if abs(decimal.as_tuple().exponent) > 324:
        raise NoWitness
    n = Fraction(decimal)
    radius = Fraction(math.ulp(value))
    if printed:
        # A printed decimal may be rounded. Never give a short literal an
        # arbitrarily wide interval: this witness is for ordinary binary64
        # expressions printed with roughly 15 significant digits.
        half_place = Fraction(10) ** decimal.as_tuple().exponent / 2
        radius = max(radius, min(half_place, abs(n) * Fraction(4, 10**15)))
    return n - radius, n + radius


def polynomial(node, text, variable, *, printed):
    """Bound the coefficients of a univariate polynomial, not sampled values."""

    def poly(part):
        return polynomial(part, text, variable, printed=printed)

    def convolve(a, b):
        if max(a) + max(b) > 32:
            raise NoWitness
        result = {}
        for i, x in a.items():
            for j, y in b.items():
                result[i + j] = add(result.get(i + j, ZERO), mul(x, y))
        return result

    match node:
        case ast.Constant():
            return {0: literal(node, text, printed=printed)}
        case ast.Name(id=name) if name in {variable, variable.removeprefix("s_")}:
            return {1: ONE}
        case ast.UnaryOp(op=op, operand=value) if isinstance(op, UNARY):
            return {
                k: neg(v) if isinstance(op, ast.USub) else v
                for k, v in poly(value).items()
            }
        case ast.BinOp(left=left, op=op, right=right) if isinstance(
            op, (ast.Add, ast.Sub)
        ):
            a = poly(left)
            for k, v in poly(right).items():
                a[k] = add(a.get(k, ZERO), neg(v) if isinstance(op, ast.Sub) else v)
            return a
        case ast.BinOp(left=left, op=ast.Mult(), right=right):
            return convolve(poly(left), poly(right))
        case ast.BinOp(left=left, op=ast.Div(), right=right):
            divisor = poly(right)
            if set(divisor) != {0}:
                raise NoWitness
            lo, hi = divisor[0]
            if lo <= 0 <= hi:
                raise NoWitness
            return {k: mul(v, (1 / hi, 1 / lo)) for k, v in poly(left).items()}
        case ast.BinOp(left=left, op=ast.Pow(), right=ast.Constant(value=n)) if (
            type(n) is int and 0 <= n <= 32
        ):
            factor, result = poly(left), {0: ONE}
            for _ in range(n):
                result = convolve(result, factor)
            return result
        case _:
            raise NoWitness


class ExponentProducts(ast.NodeTransformer):
    """Combine exponentials using exp(u) exp(v) = exp(u + v).

    For a shared nonzero power base, both powers use the same principal
    logarithm. No combining different bases or reassociating nested powers.
    """

    def visit_BinOp(self, node):
        self.generic_visit(node)
        match node:
            case ast.BinOp(
                left=ast.Call(func=ast.Name(id="exp"), args=[a]),
                op=ast.Mult(),
                right=ast.Call(func=ast.Name(id="exp"), args=[b]),
            ):
                return ast.Call(
                    func=node.left.func,
                    args=[ast.BinOp(left=a, op=ast.Add(), right=b)],
                    keywords=[],
                )
            case ast.BinOp(
                left=ast.BinOp(left=ast.Name(id=base) as c, op=ast.Pow(), right=a),
                op=ast.Mult(),
                right=ast.BinOp(left=ast.Name(id=other), op=ast.Pow(), right=b),
            ) if base == other:
                return ast.BinOp(
                    left=c, op=ast.Pow(), right=ast.BinOp(left=a, op=ast.Add(), right=b)
                )
        return node


def exponent_identity(row):
    """Prove equality before the final subtraction loses the entire residual."""
    symbols = set(row.get("symbols", ()))
    try:
        left, right = (
            expression(row[key], symbols, fixture=True) for key in ("source", "rhs")
        )
    except (ArithmeticError, SyntaxError, ValueError):
        return False
    combine = ExponentProducts()
    return ast.dump(combine.visit(left)) == ast.dump(combine.visit(right))


def corroborate(row, kind, output):
    result = judge(row, kind, output)
    if (
        result["status"] == "disagreement"
        and kind == "value"
        and output == row.get("expected") == "0"
        and row["op"] == "identity"
        and row.get("corpus") == "known_good"
        and exponent_identity(row)
    ):
        return {
            "status": "agrees",
            "reason": "exact exponent identity (same nonzero base for powers)",
        }
    if (
        result["status"] != "disagreement"
        or kind != "value"
        or row["op"] != "integrate"
    ):
        return result
    variable = row.get("variable")
    symbols = set(row.get("symbols", ()))
    if variable is None or symbols != {variable}:
        return result
    try:
        source = row["source"]
        left = expression(source, symbols)
        right = expression(output, symbols | {variable.removeprefix("s_")})
        if not any(
            type(n.value) is float
            for n in ast.walk(left)
            if isinstance(n, ast.Constant)
        ):
            return result
        wanted = polynomial(left, source, variable, printed=False)
        observed = {
            power - 1: mul((Fraction(power), Fraction(power)), bounds)
            for power, bounds in polynomial(
                right, output, variable, printed=True
            ).items()
            if power
        }
    except (ValueError, ArithmeticError, SyntaxError):
        return result
    for power in wanted.keys() | observed.keys():
        a, b = wanted.get(power, ZERO), observed.get(power, ZERO)
        if a[1] < b[0] or b[1] < a[0]:
            return result
    return {
        "status": "agrees",
        "reason": "independent coefficient differentiation within binary64 and printed rounding bounds",
    }
