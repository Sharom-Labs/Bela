"""Certify Gram roots or refute nonfinite results at a triangular specialization."""

from fractions import Fraction

from just.fuzzing._fuzz_extended_checks import bad, good, rational


def check(m, desc, got):
    match desc:
        case [
            "matrix",
            2,
            2,
            [
                ["int", diagonal],
                ["fn", "LambertW", ["int", negative]],
                ["add", ["rat", n, d], ["sym", "x"]],
                ["int", 1],
            ],
        ] if d and diagonal in (0, 1) and type(negative) is int and -16 <= negative < 0:
            x = -Fraction(n, d)
        case [
            "matrix",
            2,
            2,
            [
                ["int", diagonal],
                ["fn", "LambertW", ["int", negative]],
                ["sym", "x"],
                ["int", 1],
            ],
        ] if diagonal in (0, 1) and type(negative) is int and -16 <= negative < 0:
            x = Fraction(0)
        case _:
            return None
    if isinstance(got, (list, tuple)) and any(v is m.nan for v in got):
        # The principal W is finite. At this x the matrix is triangular.
        # Both singular values are finite even if the matrix has rank one.
        if diagonal == 0:
            return bad(
                "finite-rank-one-singular-values", x=str(x), rank=1, returned="nan"
            )
        return bad(
            "finite-invertible-singular-values", x=str(x), determinant=1, returned="nan"
        )
    if not isinstance(got, (list, tuple)) or len(got) != 2:
        return None
    return quadratic_pair(m, x, negative, diagonal, got)


def quadratic_pair(m, point, argument, diagonal, values):
    from just.fuzzing._fuzz_laurent_identity import check as same

    try:
        x = m.Symbol("x")
        w = m.LambertW(argument)
        u, v, a, b = (
            m.Symbol(f"_hunt_{label}") for label in ("x", "xbar", "w", "wbar")
        )
        atoms = {x: u, m.conjugate(x): v, w: a, m.conjugate(w): b}
        shift = m.Rational(point.numerator, point.denominator)
        t, tbar = u - shift, v - shift
        # trace(A* A) = ||A||_F^2, det(A* A) = |det A|^2.
        # A* A is positive semidefinite, so both principal outer roots
        # are nonnegative and its discriminant is nonnegative.
        trace = 1 + diagonal**2 + a * b + t * tbar
        disc = trace**2 - 4 * (diagonal - a * t) * (diagonal - b * tbar)
        signs = []
        for value in values:
            if (
                value.free_symbols - {x}
                or value.func is not m.Pow
                or value.exp != m.S.Half
            ):
                return None
            terms, radicals = [], []
            for term in m.Add.make_args(value.base):
                coefficient, part = term.as_coeff_Mul()
                if part.func is m.Pow and part.exp == m.S.Half:
                    radicals.append((rational(coefficient), part.base))
                else:
                    terms.append(term)
            if len(radicals) != 1:
                return None
            ((c, d),) = radicals
            if not c:
                return None
            signs.append(c > 0)
            scale = 4 * c * c
            if same(m, trace, 2 * m.Add(*terms).xreplace(atoms)) is None:
                return None
            if (
                same(
                    m,
                    disc,
                    m.Rational(scale.numerator, scale.denominator) * d.xreplace(atoms),
                )
                is None
            ):
                return None
        if signs[0] != signs[1]:
            return good()
    except (AttributeError, ArithmeticError, TypeError, ValueError):
        pass
    return None
