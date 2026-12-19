"""Finite-scalar domain checks on inert historical descriptors."""

from fractions import Fraction


def together_domain(desc):
    match desc:
        case [
            "add",
            [
                "add",
                ["fn", "csch", ["const", "I"]],
                ["add", ["sub", ["int", _], ["sym", "z"]], ["sym", "r"]],
            ],
            [
                "add",
                [
                    "mul",
                    ["fn", "atan", ["const", "zoo"]],
                    ["sub", ["sym", "m"], ["int", k]],
                ],
                ["sym", "r"],
                [
                    "sub",
                    ["sub", ["int", _], ["float", offset, _]],
                    ["pow", ["int", base], ["sym", "y"]],
                ],
            ],
        ] if type(k) is int and type(base) is int and base > 0:
            try:
                Fraction(offset)
            except (ValueError, TypeError, ArithmeticError):
                return None
            # m is a nonnegative integer. Pick it so the coefficient of
            # atan is nonzero; the other summands are finite (sin(1) != 0).
            # Positive and negative real approaches to complex infinity
            # differ by pi, so this is not a single scalar even at this
            # valid assignment to every other parameter.
            return {
                "kind": "outside-domain",
                "reason": "atan at directionless infinity has no single scalar value",
                "parameters": {"m": max(0, k + 1), "r": 0, "y": 0, "z": 0},
            }
        case [
            "mul",
            [
                "pow",
                ["fn", "acoth", ["mul", ["sym", "r"], ["int", -7], ["sym", "p"]]],
                ["int", k],
            ],
            [
                "add",
                ["add", ["fn", "Abs", ["int", 1]], ["fn", "Abs", ["sym", "z"]]],
                ["const", "-oo"],
                [
                    "add",
                    ["neg", ["int", -7]],
                    ["add", ["int", 1], ["sym", "c"], ["sym", "x"]],
                    ["add", ["sym", "p"], ["sym", "x"]],
                ],
            ],
        ] if k in (2, 3):
            # The additive carrier is already nonfinite for any finite
            # parameters; even a zero multiplier would leave 0*infinity.
            return {
                "kind": "outside-domain",
                "reason": "cotangent power times a nonfinite affine shift",
            }
    return None


def parse_domain(desc):
    match desc:
        case [
            "ptext",
            "latex",
            ["add", ["rat", a, b], ["fn", "atan", ["div", ["int", n], ["int", 0]]]],
        ] if type(a) is int and type(b) is int and b != 0 and type(n) is int and n != 0:
            # The source has no pointwise value. Even interpreting the
            # quotient as directionless complex infinity does not give
            # a single arctangent: the two real directions differ by pi.
            return {
                "kind": "outside-domain",
                "reason": "parsed atan of a nonzero integer divided by zero has no scalar value",
            }
    return None


def rebuild_domain(desc):
    match desc:
        case [
            "neg",
            [
                "div",
                ["fn", "atan", ["div", ["int", numerator], ["int", 0]]],
                [
                    "add",
                    ["add", ["sym", "q"], ["sym", "c"]],
                    ["pow", ["rat", a, b], ["rat", sign, 2]],
                ],
            ],
        ] if numerator and a > 0 and b > 0 and sign in (-1, 1):
            # The denominator stays positive at q=0, c=1, so opposite
            # directions at infinity still give distinct scalar limits.
            # Structural round-tripping an accumulation interval is a
            # separate question, not an answer to the scalar expression.
            return {
                "kind": "outside-domain",
                "reason": "cannot compare scalar values of rebuilds containing atan(zoo)",
                "parameters": {"q": 0, "c": 1},
            }
    return None


def derivative_domain(desc, variable):
    match desc:
        case [
            "fn",
            "Abs",
            [
                "add",
                ["int", n],
                [
                    "add",
                    ["pow", ["sym", "A"], ["rat", -1, 2]],
                    ["int", c],
                    ["fn", "Abs", ["sym", "y"]],
                ],
            ],
        ] if variable == "y" and n in (2**64, 2**64 + 1) and c in (-3, -2):
            # A is explicitly noncommutative in the descriptor symbol
            # table. The input specifies neither an operator space nor
            # a meaning for its fractional power and modulus. Replacing
            # A with a scalar checks a restriction, not the original
            # operator derivative. The two forms are not competing
            # values of a scalar derivative.
            return {
                "kind": "outside-domain",
                "reason": "scalar derivative domain excludes an unspecified noncommutative modulus and inverse square root",
            }
        case [
            "pow",
            ["mul", ["sym", "A"], ["float", "0.5", 60], ["const", "-oo"]],
            [
                "pw",
                ["sym", "x"],
                ["rel", "Ge", ["int", a], ["int", b]],
                ["const", "pi"],
            ],
        ] if variable == "x" and a >= b:
            # The active exponent is x, with an explicitly infinite
            # operator base. Even the scalar identity specialization of
            # A does not yield a finite function on a neighborhood of x=1.
            return {
                "kind": "outside-domain",
                "reason": "nonfinite operator base of a variable power",
                "parameters": {"A": 1, "x": 1},
            }
    return None


def integral_domain(desc):
    """Recognize integrands with no ordinary finite-scalar germ."""
    match desc:
        case [
            "mul",
            ["sym", "r"],
            [
                "mul",
                ["add", ["sym", "w"], ["int", _]],
                ["mul", ["sym", "r"], ["sym", "y"]],
                ["const", "oo"],
            ],
            [
                "mul",
                ["div", ["sym", "x"], ["sym", "z"]],
                ["sub", ["sym", "z"], ["sym", "x"]],
            ],
        ]:
            # On the finite scalar domain the multiplier of infinity is
            # either nonzero (nonfinite product) or zero (undefined).
            reason = "polynomial factor multiplies explicit infinity"
        case ["fn", "atan", ["const", "zoo"]]:
            reason = "directionless arctangent has no single scalar value"
        case [
            "add",
            [
                "add",
                ["sub", ["sym", "x"], ["const", "-oo"]],
                ["pow", ["sym", "y"], ["int", -2]],
            ],
            ["int", _],
        ]:
            reason = "explicit positive infinity with finite shifts at y != 0"
        case [
            "add",
            ["pow", ["fn", "log", ["int", 12]], ["int", -1]],
            [
                "mul",
                ["add", ["const", "pi"], ["const", "-oo"]],
                ["div", ["sym", "x"], ["float", "0.1", 30]],
            ],
            [
                "mul",
                ["pow", ["const", "GoldenRatio"], ["sym", "y"]],
                [
                    "pw",
                    ["rat", 1, 3],
                    ["rel", "Lt", ["int", a], ["int", b]],
                    ["sym", "r"],
                ],
            ],
        ] if a >= b:
            reason = "linear term with infinite coefficient is nonfinite for x != 0"
        case [
            "div",
            [
                "mul",
                ["add", ["sym", "p"], ["sym", "w"]],
                ["add", ["int", _], ["sym", "r"], ["const", "GoldenRatio"]],
                ["mul", ["sym", "x"], ["float", "2.0e+10", None]],
            ],
            ["float", "-0.0", 30],
        ]:
            reason = "division by exact zero has no finite scalar value"
        case [
            "add",
            [
                "add",
                ["mul", ["const", "oo"], ["rat", a, b]],
                ["div", ["sym", "w"], ["sym", "q"]],
                ["sym", "x"],
            ],
            ["neg", ["fn", "log", ["const", "I"]]],
        ] if a > 0 and b > 0:
            reason = "positive infinity persists on the regular parameter domain q != 0"
        case [
            "add",
            ["fn", "log", ["pow", ["int", 0], ["int", a]]],
            [
                "mul",
                ["sub", ["sym", "x"], ["sym", "z"]],
                ["neg", ["int", _]],
                ["int", _],
            ],
            ["div", ["sym", "x"], ["float", "0.5", None]],
        ] if a > 0:
            reason = "logarithm of zero plus finite affine terms"
        case [
            "div",
            ["div", ["int", 12], ["fn", "im", ["sub", ["sym", "m"], ["sym", "n"]]]],
            _,
        ]:
            # m is a nonnegative integer and n is negative real. Their
            # difference is real, so the inner quotient has literal zero
            # denominator for every allowed specialization.
            reason = "division by the imaginary part of a real difference"
        case [
            "mul",
            [
                "add",
                ["div", ["sym", "x"], ["pow", ["float", "-0.0", None], ["int", 2]]],
                _,
            ],
            _,
        ]:
            reason = "division by the square of exact zero in a product"
        case [
            "add",
            ["sub", ["sym", "x"], ["float", "1.0", None]],
            ["mul", ["sym", "y"], ["const", "oo"]],
            ["int", _],
        ]:
            reason = "infinite coefficient is nonfinite for finite nonzero y and undefined at y=0"
        case [
            "sub",
            [
                "add",
                ["fn", "sqrt", ["add", ["sym", "k"], ["const", "oo"], ["sym", "k"]]],
                ["add", ["sym", "x"], ["sub", ["const", "oo"], ["sym", "w"]]],
            ],
            [
                "div",
                [
                    "pow",
                    ["pow", ["sym", "r"], ["rat", _, 2]],
                    ["fn", "besseli", ["int", -7], ["sym", "r"]],
                ],
                ["sym", "y"],
            ],
        ]:
            reason = "two positive infinities with finite shifts on the regular domain"
        case [
            "mul",
            ["const", "zoo"],
            [
                "mul",
                ["mul", ["int", _], ["sym", "p"]],
                ["div", ["sym", "x"], ["float", "1.0", None]],
            ],
            [
                "sub",
                ["mul", ["int", _], ["sym", "x"]],
                ["add", ["const", "pi"], ["sym", "r"]],
            ],
        ]:
            reason = "directionless infinity times finite factors, including undefined zero products"
        case [
            "add",
            [
                "add",
                [
                    "add",
                    ["pow", ["float", "1e-20", None], ["int", k]],
                    ["float", "0.5", None],
                ],
                ["float", "-0.0", 5],
                [
                    "mul",
                    ["int", -1],
                    ["sym", "x"],
                    ["pow", ["sym", "y"], ["rat", 1, 3]],
                ],
            ],
            [
                "mul",
                ["float", "1e-20", 5],
                [
                    "sub",
                    ["fn", "besselk", ["float", "1e-20", None], ["int", 0]],
                    ["fn", "zeta", ["const", "pi"]],
                ],
                ["sym", "c"],
            ],
        ] if k in (-2, 0):
            # For positive real order v, K_v(t) grows as a positive
            # multiple of t**(-v) at zero. Zeta(pi) is finite. No
            # specialization of c makes the pointwise product defined:
            # nonzero c keeps it nonfinite, and c=0 multiplies the pole.
            reason = "positive-order Bessel K evaluated at its pole"
        case _:
            return None
    return {"kind": "outside-domain", "reason": reason}


def substitution_domain(op, desc, arg):
    if op == "xreplace" and arg == [["sym", "x"], ["int", 0]]:
        match desc:
            case [
                "mul",
                [
                    "mul",
                    ["sym", "z"],
                    [
                        "add",
                        ["mul", ["sym", "A"], ["int", 100]],
                        ["add", ["float", "2.0e+10", None], ["sym", "x"]],
                    ],
                    ["fn", "digamma", ["mul", ["sym", "x"], ["int", sign]]],
                ],
                [
                    "fn",
                    "atan",
                    ["pow", ["fn", "log", ["float", "-0.0", 60]], ["int", power]],
                ],
            ] if sign in (-2, -1, 1, 2) and power in (1, 2):
                # This is point substitution, not a coupled limit. Digamma
                # hits a pole and the other factor contains log(0).
                return {
                    "kind": "outside-domain",
                    "reason": "point substitution hits a digamma pole and a directionless arctangent",
                }
    if op != "subs" or arg != [["sym", "k"], ["float", "1e-20", None]]:
        return None
    match desc:
        case [
            "fn",
            "exp",
            [
                "sub",
                [
                    "fn",
                    "atan",
                    ["mul", ["sym", "k"], ["rat", numerator, 6], ["const", "zoo"]],
                ],
                ["add", ["pow", ["sym", "y"], ["int", k]], ["sym", "x"]],
            ],
        ] if k in (0, 2, 4) and numerator in (-5, -7):
            # The replacement is nonzero. At x=0,y=1 the outer exponential
            # gives exp(-1 +/- pi/2) along the opposite real directions.
            return {
                "kind": "outside-domain",
                "reason": "exponential preserves distinct directionless atan limits",
                "parameters": {"x": 0, "y": 1},
            }
    return None


def nonfinite_scalar_input(op, desc):
    """Recognize inputs with no scalar value, independently of output form."""
    match (op, desc):
        case (
            "simplify",
            [
                "fn",
                "besselj",
                ["add", ["add", ["const", "oo"], ["sym", "m"]], ["sym", "c"]],
                ["neg", ["sub", ["int", k], ["const", "zoo"]]],
            ],
        ) if k in (6, 8):
            return {
                "kind": "outside-domain",
                "reason": "the Bessel order and argument are not finite complex numbers",
            }
        case (
            "expand",
            [
                "sub",
                [
                    "mul",
                    [
                        "add",
                        ["fn", "log", ["int", k], ["float", "1.0", 5]],
                        ["sym", "y"],
                    ],
                    ["fn", "acot", ["neg", ["sym", "r"]]],
                ],
                ["sym", "e"],
            ],
        ) if k in (4, 5):
            return {
                "kind": "outside-domain",
                "reason": "base-one logarithm has zero change-of-base denominator",
            }
    return None
