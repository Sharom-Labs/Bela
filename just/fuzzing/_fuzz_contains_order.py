"""Exact empty-membership checks for historical interval differences."""

from fractions import Fraction

from just.fuzzing._fuzz_extended_checks import bad, good, rational


def check(m, desc, point, result):
    if point == ["sym", "c"]:
        match desc:
            case [
                "setop",
                "Complement",
                ["interval", ["int", lower], ["sym", "r"], True, True],
                ["interval", ["int", upper_set_lower], ["sym", "r"], False, False],
            ] if lower >= upper_set_lower:
                # Every point of (lower, r) is in [upper_set_lower, r],
                # even when these intervals are empty. Nonreal queries
                # are not members either; do not interpret their order.
                if result is m.false:
                    return good()
                c = m.Symbol("c", complex=True, finite=True)
                r = m.Symbol("r", real=True)
                if not hasattr(result, "free_symbols") or c not in result.free_symbols:
                    return None
                if not result.free_symbols <= {c, r}:
                    return None
                # The empty set contains no complex query. Evaluate only
                # the returned predicate at an admissible, exact point.
                upper = lower + 3
                try:
                    actual = result.xreplace({c: m.I, r: m.Integer(upper)})
                except TypeError as exc:
                    if "Invalid comparison of non-real" not in str(exc):
                        return None
                    actual = "undefined"
                if actual == "undefined" or actual is m.true:
                    return bad(
                        "empty-membership-loses-domain",
                        c="I",
                        r=upper,
                        expected=False,
                        returned="undefined" if actual == "undefined" else True,
                    )
        return None
    if point != ["sym", "k"]:
        return None
    match desc:
        case [
            "setop",
            "Complement",
            [
                "setop",
                "Union",
                ["interval", ["int", _], ["const", "-oo"], False, True],
                ["interval", ["int", lower], ["sym", "r"], False, False],
            ],
            [
                "setop",
                "SymmetricDifference",
                ["interval", ["int", cut], ["const", "oo"], True, False],
                ["interval", ["int", reversed_lower], ["rat", n, d], True, False],
            ],
        ]:
            if not d or lower <= cut or reversed_lower <= Fraction(n, d):
                return None
        case _:
            return None
    # Both reversed intervals are empty. The remaining minuend starts
    # strictly above the cut and so lies entirely in the subtrahend.
    if result is m.false:
        return good()
    if getattr(result, "func", None) is not m.And:
        return None
    k = m.Symbol("k", integer=True)
    r = m.Symbol("r", real=True)
    lo, hi = [], []
    for relation in result.args:
        if getattr(relation, "rel_op", None) not in ("<", "<=", ">", ">="):
            return None
        a, b = relation.args
        if relation.rel_op in (">", ">="):
            a, b = b, a
        try:
            if a == k and b == r or a == r and b == k:
                continue
            if a == k:
                hi.append(rational(b))
            elif b == k:
                lo.append(rational(a))
            else:
                return None
        except (ValueError, TypeError):
            return None
    if lo and hi and max(lo) > min(hi):
        return good()
    return None
