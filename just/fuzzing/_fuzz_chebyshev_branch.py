"""Exact separating specialization for Chebyshev parity at noninteger order."""

from just.fuzzing._fuzz_extended_checks import bad, good
from just.fuzzing._fuzz_gen import build


def check(m, desc, result):
    match desc:
        case ["fn", "chebyshevt", ["sym", "y"] as degree, ["rat", numerator, 2]] if (
            numerator in (-3, -2, -1)
        ):
            orders = [build(degree, m)]
            witness = {"y": "1/2"}
            points = (m.Rational(-numerator, 2),)
            expected, returned = {
                -3: ("I/2", "I*sqrt(5)/2"),
                -2: ("0", "I"),
                -1: ("1/2", "I*sqrt(3)/2"),
            }[numerator]
        case [
            "fn",
            "chebyshevt",
            [
                "div",
                [
                    "pw",
                    ["sub", ["sym", "x"], ["sym", "n"]],
                    ["rel", "Eq", ["sym", "x"], ["sub", ["sym", "x"], ["int", j]]],
                    ["pow", ["sym", "x"], ["int", -1]],
                ],
                ["sub", ["pow", ["sym", "x"], ["int", 2]], ["sym", "k"]],
            ] as degree,
            [
                "add",
                ["sub", ["float", "-2.5", None], ["int", -1]],
                ["pow", ["div", ["const", "-oo"], ["int", divisor]], ["int", -2]],
            ],
        ] if type(j) is int and j and type(divisor) is int and divisor > 0:
            x, k = (build(["sym", name], m) for name in ("x", "k"))
            # On the regular finite domain the condition x=x-j is false.
            # The three order trees agree there by ordinary field algebra.
            orders = [build(degree, m), 1 / (x * (x**2 - k)), 1 / (x**3 - k * x)]
            witness = {"x": 1, "k": -1, "n": -1}
            points = (m.Rational(3, 2), m.Float("1.5"))
            expected, returned = "I/2", "I*sqrt(5)/2"
        case _:
            return None
    # The half-degree identity is T_(1/2)(z)=sqrt((1+z)/2) on
    # the principal branch. Only *integer* degree admits reflection.
    for order in orders:
        for z in points:
            if result == m.chebyshevt(order, -z, evaluate=False):
                return good()
            if any(
                result == (-m.S.One) ** other * m.chebyshevt(other, z, evaluate=False)
                # T_other(1)=1 from cos(other*acos(1)); the reference
                # may fold this factor while applying the invalid parity.
                or (z == 1 and result == (-m.S.One) ** other)
                for other in orders
            ):
                return bad(
                    "chebyshev-noninteger-reflection",
                    **witness,
                    expected=expected,
                    returned=returned,
                )
    return None


def check_evalf(m, desc, result):
    match desc:
        case [
            "fn",
            "chebyshevt",
            ["add", ["sym", "x"], ["neg", ["int", k]]],
            ["fn", "acot", ["sub", ["int", 5], ["sym", "x"]]],
        ] if k in (3, 5):
            x = build(["sym", "x"], m)
            order = x - k
            if result == m.chebyshevt(
                order, m.acot(5 - x, evaluate=False), evaluate=False
            ):
                return good()
            expected_carrier = m.chebyshevt(
                order, m.acot(x - 5, evaluate=False), evaluate=False
            )
            factors = list(m.Mul.make_args(result))
            if len(factors) != 2 or expected_carrier not in factors:
                return None
            factors.remove(expected_carrier)
            (reflection,) = factors
            if not reflection.is_Pow:
                return None
            from just.fuzzing._fuzz_extended_checks import rational
            from just.fuzzing._wigner_certificates import dyadic

            base = reflection.base
            degree_terms = list(m.Add.make_args(reflection.exp))
            if x not in degree_terms or len(degree_terms) != 2:
                return None
            degree_terms.remove(x)
            (offset,) = degree_terms

            def exact(e):
                return dyadic(e) if e.is_Float else rational(e)

            try:
                if (exact(base), exact(offset)) != (-1, -k):
                    return None
            except (AttributeError, TypeError, ValueError):
                return None
            # At x=15/2, t=atan(2/5) is in (0,1/2). Thus acos(t)
            # is strictly between pi/3 and pi/2. Multiplying by 5/2
            # or 9/2 cannot land on a zero of cosine. The reflected
            # value is nonzero imaginary, while T_order(-t) is real.
            return bad(
                "chebyshev-noninteger-reflection-in-evalf",
                x="15/2",
                expected="real",
                returned="nonzero imaginary",
            )
    return None
