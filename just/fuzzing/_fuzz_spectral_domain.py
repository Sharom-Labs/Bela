"""Reject raw matrix inputs outside the finite matrix field."""

from fractions import Fraction

from just.fuzzing._fuzz_gen import SYMBOLS

OPS = frozenset({"eigenvals", "eigenvects", "jordan_form", "inv"})


def check(desc, *, rectangular=False):
    def finite_leaf(node):
        match node:
            case ["int", n] if type(n) is int:
                return True
            case ["rat", a, b] if type(a) is int and type(b) is int and b:
                return True
            case ["sym", name] if name in SYMBOLS:
                return SYMBOLS[name].get("commutative") is not False
        return False

    def obstruction(node):
        match node:
            case ["const", "oo" | "-oo" | "zoo"]:
                return "explicit infinite entry"
            case ["add", *terms] if (
                sum(t in (["const", "oo"], ["const", "-oo"]) for t in terms) == 1
            ):
                if all(
                    finite_leaf(t) or t in (["const", "oo"], ["const", "-oo"])
                    for t in terms
                ):
                    return "finite affine shift of an explicit infinity"
            case ["fn", "atan", ["const", "zoo"]]:
                return "directionless arctangent entry is not a scalar"
            case ["mul", ["const", "oo" | "-oo"], ["sym", name]] if (
                SYMBOLS.get(name, {}).get("odd") is True
            ):
                return "infinity scaled by a nonzero odd integer"
            case ["mul", ["const", "oo" | "-oo"], term, ["float", literal, _]] if (
                finite_leaf(term)
            ):
                try:
                    if Fraction(literal):
                        return "infinity times finite factors (undefined if a factor is zero)"
                except (TypeError, ValueError, ArithmeticError):
                    pass
            case ["div", numerator, ["int", 0]] if finite_leaf(numerator):
                return "division by literal zero"
            case ["div", ["const", "oo" | "-oo"], ["float", literal, _]]:
                try:
                    if Fraction(literal):
                        return "infinity divided by a finite nonzero scalar"
                except (TypeError, ValueError, ArithmeticError):
                    pass
            case ["sub", term, ["const", "oo" | "-oo"]] if finite_leaf(term):
                return "finite affine shift of an explicit infinity"
            case ["sub", ["const", "oo" | "-oo"], term] if finite_leaf(term):
                return "finite affine shift of an explicit infinity"
            case ["div", numerator, ["float", literal, _]] if finite_leaf(numerator):
                try:
                    if Fraction(literal) == 0:
                        return "division by literal zero"
                except (TypeError, ValueError, ArithmeticError):
                    pass
        return None

    match desc:
        case ["matrix", rows, cols, entries] if (
            (rectangular or rows == cols)
            and rows > 0
            and cols > 0
            and len(entries) == rows * cols
        ):
            for i, entry in enumerate(entries):
                if (reason := obstruction(entry)) is not None:
                    # Even with all symbols specialized to finite values, the
                    # entry is nonfinite or undefined. The ordinary matrix
                    # problem assumes a matrix over a finite scalar field.
                    return {
                        "kind": "outside-domain",
                        "reason": reason,
                        "entry": list(divmod(i, cols)),
                    }
    return None
