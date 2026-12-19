"""Exact right-hand germs for selected inert historical series descriptors."""

from math import factorial

from just.fuzzing._fuzz_extended_checks import bad, good
from just.fuzzing._fuzz_gen import build


def _reciprocal_sinc_germ(m, x, numerator, center, result):
    # On the regular parameter domain center != 0, the denominator
    # is center + 5*x²/3 + O(x^4). Both forms below have the same
    # domain: the expanded coefficient denominator is 3*center².
    remainder = m.Order(x**3, x)
    constant = numerator / center
    scale = numerator * 5 * x**2
    if result in (
        constant - scale / (3 * center**2) + remainder,
        constant - scale / m.expand(3 * center**2) + remainder,
        constant - (scale / 3) / center**2 + remainder,
    ):
        return {**good(), "scope": "requested-series-germ"}
    return None


def check(m, op, desc, arg, result):
    if not isinstance(result, m.Expr):
        return None
    if op == "series" and arg == ["0", 4]:
        if (proof := _rounded_affine_sinc(m, desc, result)) is not None:
            return proof
    match (op, desc):
        case (
            "nseries",
            [
                "mul",
                ["int", scale],
                [
                    "fn",
                    "sinc",
                    [
                        "mul",
                        ["fn", "Max", ["int", size], ["const", "E"]],
                        ["add", ["float", "1e-20", None], ["sym", "x"]],
                        ["add", ["sym", "y"], ["const", "GoldenRatio"], ["sym", "p"]],
                    ],
                ],
            ],
        ) if scale in (-7, -5) and size == 2**64 + 1 and arg is None:
            x, y, p = (build(["sym", name], m) for name in "xyp")
            sample = {p: m.S.One, y: -1 - m.GoldenRatio}
            phase = size * (x + m.Float("1e-20")) * (y + m.GoldenRatio + p)
            phase = m.expand_mul(phase)
            if result == scale * m.sin(phase) / phase or (
                result.getO() == m.Order(x**3, x) and result.xreplace(sample) == m.nan
            ):
                # The source argument is identically zero after specialization,
                # not merely zero at the center. The retained denominator in
                # the quotient and the Taylor coefficients give undefined values.
                return bad(
                    "sinc-series-loses-zero-factor",
                    p=1,
                    y="-1-GoldenRatio",
                    expected=scale,
                    returned="undefined",
                )
        case (
            "series",
            [
                "add",
                [
                    "add",
                    [
                        "mul",
                        ["float", "-0.0", 5],
                        ["sub", ["sym", "y"], ["int", shift]],
                    ],
                    ["add", ["fn", "log", ["sym", "n"]], ["fn", "cos", ["sym", "y"]]],
                ],
                [
                    "fn",
                    "Mod",
                    [
                        "pow",
                        ["div", ["const", "EulerGamma"], ["int", size]],
                        ["rat", 1, 2],
                    ],
                    [
                        "add",
                        ["add", ["int", 6], ["sym", "y"]],
                        ["mul", ["sym", "q"], ["sym", "m"]],
                        ["div", ["int", 3], ["sym", "x"]],
                    ],
                ],
            ],
        ) if shift in (0, 2) and size == 2**64 + 1 and arg == ["0", 4]:
            x, y, n, q, k = (
                build(["sym", name], m) for name in ("x", "y", "n", "q", "m")
            )
            root = m.sqrt(size) * m.sqrt(m.EulerGamma)
            constant = m.log(n) + m.cos(y) + root / size
            modulus = 6 + y + q * k + 3 / x
            remainder = m.Order(x**4, x)
            # For every fixed finite admissible parameter assignment,
            # the modulus is real and tends to +oo as x approaches 0
            # from the right. Thus the remainder is exactly the positive
            # constant numerator on a sufficiently small neighborhood.
            # Both observed floor coefficients are also zero after
            # specialization: each denominator is a nonzero multiple
            # of zoo, and the numerator is finite.
            floors = result.atoms(m.floor)
            if len(floors) == 1:
                (floor,) = floors
                (ratio,) = floor.args
                factors = m.Mul.make_args(ratio)
                factored = len(factors) == 4 and set(factors) == {
                    m.Rational(1, size),
                    m.sqrt(size),
                    m.sqrt(m.EulerGamma),
                    m.Pow(y + m.zoo, -1),
                }
                if ratio == root / (size * y + m.zoo) or factored:
                    u = m.Dummy("floor_value")
                    core = result.removeO().xreplace({floor: u})
                    if (
                        result.getO() in (None, remainder)
                        and m.expand_mul(core - constant + modulus * u) == 0
                    ):
                        return {**good(), "scope": "requested-series-germ"}
            if result in (constant, constant + remainder):
                return {**good(), "scope": "requested-series-germ"}
        case (
            "series",
            [
                "add",
                ["pow", ["int", n], ["int", -1]],
                [
                    "fn",
                    "sinc",
                    [
                        "add",
                        ["add", ["int", 12], ["sym", "r"], ["int", 1]],
                        ["mul", ["sym", "x"], ["const", "EulerGamma"]],
                    ],
                ],
            ],
        ) if n in (1, 2) and arg == ["1", 6]:
            x, r = (build(["sym", name], m) for name in "xr")
            d = m.EulerGamma
            h = x - 1
            center = 13 + r + d
            for phase in (13 + r + d * x, center + d * h):
                if result == m.Rational(1, n) + m.sin(phase) / phase:
                    # The quotient is exact on a punctured neighborhood
                    # even at center=0, since d is strictly positive.
                    return {**good(), "scope": "requested-series-germ"}
            if result.getO() == m.Order(h**6, (x, 1)):
                core = result.removeO()
                if m.sin(center) / center in m.Add.make_args(core):
                    sample = {r: -13 - d}
                    if (m.sin(center) / center).xreplace(sample) == m.nan:
                        return bad(
                            "sinc-series-loses-zero-center",
                            r="-13-EulerGamma",
                            expected=str(1 + m.Rational(1, n)),
                            returned="undefined constant coefficient",
                        )
        case (
            "nseries",
            [
                "fn",
                "Mod",
                ["pow", ["sym", "o"], ["int", power]],
                [
                    "mul",
                    [
                        "pw",
                        ["div", ["sym", "x"], ["sym", "p"]],
                        [
                            "rel",
                            "Le",
                            ["div", ["sym", "y"], ["sym", "z"]],
                            ["sub", ["sym", "k"], ["int", 6]],
                        ],
                        ["div", ["sym", "z"], ["sym", "x"]],
                    ],
                    ["mul", ["sym", "y"], ["const", "EulerGamma"]],
                ],
            ],
        ) if power in (-1, 0) and arg is None:
            x, y, z, p, k, o = (build(["sym", name], m) for name in "xyzpko")
            c = o**power
            guard = m.Ge(k, 6 + y / z)
            at_center = m.Piecewise((m.zoo, guard), (0, True))
            floor = m.floor(c * at_center / (m.EulerGamma * y))
            divisor = m.Piecewise((x / p, guard), (z / x, True))
            if result in (
                c - m.EulerGamma * y * divisor * floor,
                c - m.EulerGamma * y * z * floor / x + m.Order(x**3, x),
            ):
                # At the witness the active divisor is gamma*x. The true
                # remainder is finite in [0,gamma*x) at every x>0, but
                # the returned expression uses floor(zoo).
                return bad(
                    "mod-series-conditional-vanishing-divisor",
                    k=7,
                    y=1,
                    z=1,
                    p=1,
                    o=1,
                    expected="O(x)",
                    returned="undefined floor",
                )
        case (
            "nseries",
            [
                "div",
                ["mul", ["sym", "z"], ["int", 3]],
                [
                    "add",
                    ["div", ["int", 10], ["fn", "sinc", ["sym", "x"]]],
                    ["sym", "k"],
                    [
                        "add",
                        ["fn", "digamma", ["sym", "r"]],
                        ["sym", "o"],
                        ["fn", "sin", ["rat", n, 4]],
                    ],
                ],
            ],
        ) if n in (3, 5):
            x, z = (build(["sym", name], m) for name in ("x", "z"))
            k, o, r = (build(["sym", name], m) for name in ("k", "o", "r"))
            center = 10 + k + o + m.digamma(r) + m.sin(m.Rational(n, 4))
            return _reciprocal_sinc_germ(m, x, 3 * z, center, result)
        case (
            "series",
            [
                "mul",
                ["fn", "acot", ["sym", "y"]],
                [
                    "fn",
                    "sinc",
                    [
                        "add",
                        ["sym", "x"],
                        ["add", ["sym", "x"], ["sym", "x"], ["int", offset]],
                        ["mul", ["const", "pi"], ["sym", "m"], ["sym", "q"]],
                    ],
                ],
            ],
        ) if offset in (1, 2) and arg == ["0", 3]:
            x, y, k, q = (build(["sym", name], m) for name in ("x", "y", "m", "q"))
            center = offset + m.pi * k * q
            # k*q is rational and offset is nonzero, so this center
            # cannot vanish (including when k*q=0).
            a = m.acot(y)
            b, c = a * m.sin(center), a * m.cos(center)
            poly = (
                b / center
                + x * (3 * c / center - 3 * b / center**2)
                + x**2
                * (
                    9 * b / center**3
                    - 9 * c / center**2
                    - m.Rational(9, 2) * b / center
                )
            )
            phase = center + 3 * x
            if result in (poly + m.Order(x**3, x), a * m.sin(phase) / phase):
                return {**good(), "scope": "requested-series-germ"}
        case ("series", ["fn", "sinc", ["fn", "sqrt", ["sym", "x"]]]) if (
            arg and arg[0] == "0" and 1 <= arg[1] <= 12
        ):
            x = build(["sym", "x"], m)
            n = arg[1]
            exact = m.sin(m.sqrt(x)) / m.sqrt(x)
            truncated = m.Add(
                *(m.Rational((-1) ** j, factorial(2 * j + 1)) * x**j for j in range(n)),
                m.Order(x**n, (x, 0)),
            )
            # The odd sine powers cancel the square root denominator and
            # give an ordinary Taylor germ, including on the right side.
            if result in (exact, truncated):
                return {**good(), "scope": "requested-series-germ"}
        case (
            "series",
            ["fn", "Mod", ["fn", "sinc", ["fn", "exp", ["sym", "x"]]], ["sym", "y"]],
        ) if arg == ["1", 2]:
            x, y = (build(["sym", name], m) for name in ("x", "y"))
            center = m.sin(m.E) / m.E
            removed = y * m.floor(m.sinc(m.E) / y)
            slope = m.cos(m.E) - center
            if result in (
                center + (x - 1) * slope - removed + m.Order((x - 1) ** 2, (x, 1)),
                m.sin(m.exp(x)) / m.exp(x) - removed,
            ):
                # E lies between pi/2 and pi, so center>0 and slope<0.
                # At y=center the ratio decreases from 1, so its floor
                # on the right germ is 0, not the point value 1.
                return bad(
                    "mod-series-floor-jump",
                    y="sinc(E)",
                    expected="sinc(E)",
                    returned="0",
                )
        case (
            "series",
            ["fn", "acot", ["div", ["int", -1], ["sub", ["int", k], ["sym", "y"]]]],
        ) if k in (-7, -6):
            y = build(["sym", "y"], m)
            a = -1 / (k - y)
            if result == m.acot(a, evaluate=False):
                return {**good(), "scope": "requested-series-germ"}
            if result == -m.acot(-a, evaluate=False):
                return bad(
                    "acot-series-reflected-constant",
                    y="oo",
                    expected="pi/2",
                    returned="-pi/2",
                )
        case (
            "nseries",
            [
                "add",
                [
                    "mul",
                    [
                        "div",
                        ["mul", ["int", 2], ["rat", 1, 2]],
                        ["fn", "cos", ["float", "-0.0", 60]],
                    ],
                    ["neg", ["fn", "Abs", ["sym", "x"]]],
                    [
                        "mul",
                        ["fn", "Min", ["sym", "r"], ["int", -1]],
                        ["add", ["sym", "x"], ["int", 2], ["int", k]],
                    ],
                ],
                ["neg", ["fn", "sinc", ["div", ["sym", "x"], ["int", 100]]]],
            ],
        ) if k in (2, 4):
            x, r = (build(["sym", name], m) for name in ("x", "r"))
            # On the right punctured germ Abs(x)=x. The sinc quotient
            # is exact there and its remainder after degree two is O(x^4).
            poly = -(k + 2) * x * m.Min(r, -1) - x**2 * m.Min(r, -1)
            exact = poly - 100 * m.sin(x / 100) / x
            truncated = poly - 1 + x**2 / 60000 + m.Order(x**3, (x, 0))
            if result in (exact, truncated):
                return {**good(), "scope": "requested-series-germ"}
        case (
            "series",
            [
                "fn",
                "acot",
                [
                    "div",
                    ["mul", ["float", "2.0e+10", 30], ["sym", "y"]],
                    ["add", ["float", "-2.5", 60], ["rat", 1, 2], ["sym", "x"]],
                ],
            ],
        ) if arg == ["1", 2]:
            x, y = (build(["sym", name], m) for name in ("x", "y"))
            c = m.Float(20000000000, 60)
            linear = c * y * (x - 1) / (1 + c**2 * y**2)
            order = m.Order((x - 1) ** 2, (x, 1))
            # Away from its poles acot has derivative -1/(1+t**2).
            # At y=0 the argument is identically zero and this slope vanishes.
            if result == m.acot(-c * y, evaluate=False) + linear + order:
                return {**good(), "scope": "requested-series-germ"}
            if result == -m.acot(c * y, evaluate=False) + linear + order:
                # At y=0 the input is constant pi/2 near x=1, not
                # -pi/2; the purported linear coefficient vanishes.
                return bad(
                    "acot-series-reflected-constant",
                    x=1,
                    y=0,
                    expected="pi/2",
                    returned="-pi/2",
                )
    return None


def _rounded_affine_sinc(m, desc, result):
    match desc:
        case [
            "add",
            [
                "fn",
                "sinc",
                [
                    "add",
                    ["div", ["int", -2], ["float", "-2.5", 60]] as cdesc,
                    ["mul", ["sym", "y"], ["sym", "x"]],
                ],
            ],
            ["fn", "tan", ["mul", ["sym", "y"], ["fn", "Min", ["int", 5], ["int", 5]]]],
            [
                "sub",
                ["mul", ["fn", "cos", ["int", n]], ["sub", ["sym", "x"], ["sym", "r"]]],
                ["sym", "k"],
            ],
        ] if n in (2**64 + 1, 2**64 + 3):
            pass
        case _:
            return None
    x, y, r, k = (build(["sym", name], m) for name in "xyrk")
    c = build(cdesc, m)
    phase = c + x * y
    offset = m.tan(5 * y) + m.cos(n) * (x - r) - k
    scope = {**good(), "scope": "rounded-series-germ"}
    if result == m.expand_mul(offset) + m.sin(phase) / phase:
        # The quotient is exact in the punctured germ, where c != 0
        # ensures its denominator cannot vanish sufficiently near x=0.
        return scope
    if result.getO() != m.Order(x**4, x):
        return None
    from just.fuzzing._wigner_certificates import dyadic

    tail = m.expand_mul(result.removeO()) - m.expand_mul(offset)
    coeffs = {}
    for term in m.Add.make_args(tail):
        coeff, monomial = term.as_coeff_Mul()
        for j in range(4):
            if monomial == x**j * y**j:
                break
        else:
            return None
        if (
            j in coeffs
            or type(coeff) is not m.Float
            or coeff._prec != 203
            or abs(coeff._mpf_[2]) > 512
        ):
            return None
        coeffs[j] = dyadic(coeff)
    if len(coeffs) != 4:
        return None
    try:
        from flint import arb, arb_series, fmpq
        from just.referee._referee import precision
    except ImportError:
        return None

    def exact(value):
        return arb(fmpq(value.numerator, value.denominator))

    with precision(320):
        t = arb_series([exact(dyadic(c)), 1], prec=4)
        jet = t.sin() / t
        # Certify a relative forward error below 2**(-196) on
        # each returned coefficient; no claim of correct rounding.
        tolerance = arb(2) ** -196
        if all(
            abs(exact(coeffs[j]) - jet[j]) < tolerance * abs(jet[j]) for j in range(4)
        ):
            return scope
    return None
