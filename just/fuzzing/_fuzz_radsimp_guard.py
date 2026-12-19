"""Check finite affine guards in historical simplification inputs."""

from fractions import Fraction

from just.fuzzing._fuzz_extended_checks import good
from just.fuzzing._fuzz_gen import build
from just.fuzzing._wigner_certificates import dyadic


def check(m, desc, got):
    match desc:
        case [
            "add",
            ["add", ["sym", "y"], ["fn", "asec", ["const", "pi"]]] as left,
            [
                "pw",
                ["add", ["int", a], ["int", b]],
                [
                    "rel",
                    "Ne",
                    ["add", ["float", literal, precision], ["sym", "x"]],
                    ["sym", "x"],
                ],
                ["sub", ["sym", "k"], ["int", _]],
            ],
            ["fn", "cos", ["fn", "Abs", ["sym", "p"]]] as right,
        ]:
            pass
        case [
            "pw",
            ["div", ["sym", "z"], ["int", 2]] as selected,
            [
                "rel",
                "Ne",
                ["add", ["sym", "y"], ["rat", n, d]],
                ["add", ["sym", "y"], ["const", "E"]],
            ],
            ["add", ["int", _], ["sym", "y"], ["int", _]],
        ] if d and Fraction(n, d) < 0:
            # The rational offset is negative and E > 0; on the finite
            # complex domain the common y cancels without a special case.
            if got == build(selected, m) or got == build(desc, m):
                return good()
            return None
        case [
            "pw",
            ["pow", ["int", 5], ["int", 2 | 4]],
            ["rel", "Eq", ["sym", "x"], ["add", ["sym", "x"], ["const", "E"]]],
            ["div", ["sym", "k"], ["sym", "p"]] as fallback,
        ]:
            # On the finite domain, x=x+E is impossible. The positive
            # denominator p in the live arm cannot introduce a pole.
            if got == build(fallback, m) or got == build(desc, m):
                return good()
            return None
        case _:
            return None
    try:
        # The exact stored dyadic offset must be nonzero. Over the finite
        # complex domain x + offset != x, so only the first arm is live.
        if not Fraction(literal) or not dyadic(build(["float", literal, precision], m)):
            return None
        expected = build(left, m) + m.Integer(a + b) + build(right, m)
        if got == expected or got == build(desc, m):
            return good()
    except (ValueError, AttributeError, ArithmeticError, TypeError):
        pass
    return None
