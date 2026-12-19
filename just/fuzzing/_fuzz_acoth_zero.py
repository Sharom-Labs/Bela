"""Check the zero specialization before eager inverse cotangent sign extraction."""

from fractions import Fraction as Q

from just.fuzzing._fuzz_extended_checks import bad, good


def quotient_probe(desc):
    """Return the raw acoth argument, divisor, and a finite zero witness."""
    match desc:
        case [
            "fn",
            "acoth",
            [
                "div",
                ["mul", ["sym", "x"], ["int", -1]],
                ["add", ["rat", a, b], ["sym", "r"]],
            ] as arg,
        ]:
            r = 0 if Q(a, b) else 1
            return arg, ["int", 1], {"x": 0, "r": r}, "-I*pi"
        case [
            "div",
            ["fn", "acoth", ["neg", ["sym", "z"]] as arg],
            [
                "fn",
                "polygamma",
                [
                    "add",
                    ["div", ["sym", "k"], ["sym", "p"]],
                    ["add", ["sym", "p"], ["int", a], ["int", b]],
                ],
                ["add", ["sym", "x"], ["sym", "n"]],
            ] as divisor,
        ]:
            # p=1 makes the order k+1+a+b, and x+n=1. At order
            # one the divisor is the convergent sum zeta(2)=pi**2/6.
            return (
                arg,
                divisor,
                {"z": 0, "k": -a - b, "p": 1, "x": 2, "n": -1},
                "-6*I/pi",
            )
    return None


def acot_product(m, build, desc, result):
    match desc:
        case [
            "mul",
            [
                "fn",
                "chebyshevt",
                ["int", 1],
                ["fn", "exp", ["mul", ["sym", "x"], ["const", "E"], ["sym", "x"]]],
            ] as left,
            [
                "mul",
                ["fn", "acot", ["neg", ["sym", "y"]] as arg],
                [
                    "div",
                    ["mul", ["rat", a, b], ["int", c]],
                    ["add", ["sym", "z"], ["sym", "p"]],
                ] as fraction,
                ["fn", "gamma", ["fn", "exp", ["sym", "x"]]] as gamma,
            ],
        ]:
            # x=y=z=0, p=1 makes T_1(1)=Gamma(1)=1 with no pole.
            scale = Q(a, b) * c
            if not scale:
                return None
            z = build(arg, m)
            factor = build(left, m) * build(fraction, m) * build(gamma, m)
            if result == factor * m.acot(z, evaluate=False):
                return good()
            if result == -factor * m.acot(-z, evaluate=False):
                return bad(
                    "acot-zero-reflection",
                    x=0,
                    y=0,
                    z=0,
                    p=1,
                    difference=f"{scale * -1}*pi",
                )
    return None


def apart_probe(m, build, desc, result):
    match desc:
        case [
            "fn",
            "acoth",
            [
                "add",
                ["mul", ["rat", _, b], ["int", 0]],
                ["neg", ["sym", "p"]],
                ["mul", ["sym", "r"], ["sym", "z"]],
            ] as arg,
        ] if b:
            z = build(arg, m)
            if result == m.acoth(z, evaluate=False):
                return good()
            if result == -m.acoth(-z, evaluate=False):
                return bad("acoth-zero-reflection", p=1, r=1, z=1, difference="-I*pi")
        case [
            "mul",
            ["sym", "x"] as x,
            [
                "div",
                ["mul", ["sym", "o"], ["pow", ["sym", "z"], ["sym", "w"]]] as numerator,
                ["fn", "acoth", ["sub", ["int", -1], ["sym", "w"]] as arg],
            ],
        ]:
            a = build(arg, m)
            factor = build(x, m) * build(numerator, m)
            if result == factor / m.acoth(a, evaluate=False):
                return good()
            if result == -factor / m.acoth(-a, evaluate=False):
                # At w=-1 the argument is zero, not a pole of acoth.
                # Both denominators are nonzero: +/- I*pi/2.
                return bad(
                    "reciprocal-acoth-zero-reflection",
                    w=-1,
                    o=1,
                    x=1,
                    z=1,
                    difference="4*I/pi",
                )
    return None


def trigsimp_probe(m, build, desc, result):
    match desc:
        case ["fn", "acot", ["neg", ["mul", ["sym", "c"], ["int", 1]]] as arg]:
            f, parameter, difference = m.acot, "c", "-pi"
        case ["fn", "acoth", ["neg", ["mul", ["int", 2], ["sym", "x"]]] as arg]:
            f, parameter, difference = m.acoth, "x", "-I*pi"
        case ["fn", "acoth", ["neg", ["sym", "x"]] as arg]:
            f, parameter, difference = m.acoth, "x", "-I*pi"
        case [
            "pow",
            ["float", "3.14159", None] as base,
            [
                "mul",
                ["fn", "acot", ["neg", ["sym", "y"]] as arg],
                ["fn", "tan", ["mul", ["rat", a, b], ["sym", "z"]]] as tangent,
            ],
        ] if a and b:
            z = build(arg, m)
            v, scale = build(base, m), build(tangent, m)
            if result == v ** (scale * m.acot(z, evaluate=False)):
                return good()
            if result == v ** (-scale * m.acot(-z, evaluate=False)):
                # tan(pi/4)=1 and the stored positive dyadic base is >1.
                # The reflected expression is strictly smaller.
                return bad(
                    "acot-reflection-in-exponent",
                    y=0,
                    z=f"{Q(b, 4 * a)}*pi",
                    expected="base**(pi/2)",
                    returned="base**(-pi/2)",
                )
            return None
        case _:
            return None
    z = build(arg, m)
    if result == f(z, evaluate=False):
        return good()
    if result == -f(-z, evaluate=False):
        return bad(
            "inverse-cotangent-zero-reflection", **{parameter: 0}, difference=difference
        )
    return None


def powsimp_probe(m, build, desc, result):
    match desc:
        case ["pow", ["fn", "acoth", ["neg", ["sym", "z"]] as arg], ["int", -1]]:
            z = build(arg, m)
            if result == 1 / m.acoth(z, evaluate=False):
                return good()
            if result == -1 / m.acoth(-z, evaluate=False):
                return bad("reciprocal-acoth-zero-reflection", z=0, difference="4*I/pi")
        case [
            "fn",
            "acot",
            [
                "mul",
                ["mul", ["sym", "x"], ["sym", "x"], ["rat", -1, 2]],
                ["add", ["rat", _, d], ["sym", "y"], ["sym", "y"]],
            ] as arg,
        ] if d:
            z = build(arg, m)
            if result == m.acot(z, evaluate=False):
                return good()
            if result == -m.acot(-z, evaluate=False):
                return bad("acot-zero-reflection", x=0, y=0, difference="-pi")
        case [
            "fn",
            "acoth",
            [
                "sub",
                ["fn", "acot", ["int", n]],
                ["mul", ["sym", "x"], ["pow", ["sym", "p"], ["sym", "c"]]],
            ] as arg,
        ] if type(n) is int and n < 0:
            # acot at these nonzero real constants is odd. At p=1 and
            # c=0 the multiplier of x is one, so this x gives zero.
            z = build(arg, m)
            if result == m.acoth(z, evaluate=False):
                return good()
            if result == -m.acoth(-z, evaluate=False):
                return bad(
                    "acoth-zero-reflection",
                    x=f"-acot({-n})",
                    p=1,
                    c=0,
                    difference="-I*pi",
                )
        case [
            "add",
            [
                "mul",
                [
                    "fn",
                    "acot",
                    ["mul", ["float", "3.14159", 5], ["sym", "x"], ["int", -1]] as arg,
                ],
                ["int", 2],
            ],
            ["int", 4],
            [
                "mul",
                [
                    "mul",
                    ["add", ["int", 2], ["int", -7]],
                    ["pow", ["int", -7], ["int", 3]],
                    ["pow", ["int", -2], ["int", 4 | 5]],
                ],
                ["fn", "sqrt", ["pow", ["sym", "n"], ["rat", 1, 3]]],
                [
                    "mul",
                    ["add", ["sym", "p"], ["sym", "r"], ["int", 2]],
                    ["fn", "airyai", ["sym", "p"]],
                ],
            ] as offset,
        ]:
            z = build(arg, m)
            # The offset carries over unchanged, with the same principal
            # sixth root. It is finite at n=-1, p=1, r=0.
            # Match the original offset before any broader power rewrite.
            rest = 4 + build(offset, m)
            if result == rest + 2 * m.acot(z, evaluate=False):
                return good()
            if result == rest - 2 * m.acot(-z, evaluate=False):
                return bad(
                    "acot-zero-reflection", x=0, n=-1, p=1, r=0, difference="-2*pi"
                )
    return None


def factor_probe(m, build, desc, result):
    match desc:
        case [
            "fn",
            "acoth",
            ["mul", ["sub", ["const", "I"], ["sym", "x"]], ["sym", "p"]] as arg,
        ]:
            p, x = (build(["sym", name], m) for name in ("p", "x"))
            # Constructor expansion may distribute p; the two terms
            # still cancel at the finite specialization x=I, p=1.
            for a in (build(arg, m), p * m.I - p * x):
                if result == m.acoth(a, evaluate=False):
                    return good()
                if result == -m.acoth(-a, evaluate=False):
                    return bad("acoth-zero-reflection", x="I", p=1, difference="-I*pi")
        case ["fn", "acoth", ["neg", ["fn", "elliptic_k", ["sym", "y" | "p"]] as arg]]:
            a = build(arg, m)
            # The principal K(y) integral has integrand
            # (1 - y*sin(t)**2)**(-1/2). Its real part is nonnegative
            # everywhere and strictly positive near t=0 for finite y.
            # This holds on the regular cut boundary too: the interior
            # inverse-square-root singularity is integrable for y > 1.
            # Thus K(y) cannot hit the acoth(0) exception. At nonzero
            # arguments reflection exchanges the two principal logs in
            # (log(1+1/z) - log(1-1/z))/2, with the same poles.
            if result in (m.acoth(-a, evaluate=False), -m.acoth(a, evaluate=False)):
                return good()
        case [
            "pow",
            ["fn", "acot", ["mul", ["sym", "r"], ["int", scale], ["sym", "y"]] as arg],
            ["int", n],
        ] if type(scale) is int and scale < 0 and n in (2, 4):
            a = build(arg, m)
            # At nonzero arguments acot(a)=atan(1/a) is odd on its
            # principal domain. At zero the two unreflected calls
            # coincide, so even powers still agree.
            if any(result == m.acot(z, evaluate=False) ** n for z in (a, -a)):
                return good()
        case [
            "fn",
            "acot",
            [
                "sub",
                [
                    "fn",
                    "root",
                    ["pow", ["sym", "m"], ["int", -1]],
                    ["pow", ["sym", "p"], ["int", degree]],
                ],
                ["int", offset],
            ],
        ] if degree in (-1, 0) and type(offset) is int and offset > 1:
            order, p = (build(["sym", name], m) for name in ("m", "p"))
            # At every regular point m is a positive integer. The root
            # equals m**(-p) or m**(-1), hence is at most one; subtracting
            # offset > 1 excludes the exceptional zero of acot parity.
            a = order ** (-p if degree == -1 else -1) - offset
            if result in (m.acot(a, evaluate=False), -m.acot(-a, evaluate=False)):
                return good()
        case [
            "fn",
            "acoth",
            ["mul", ["sub", ["const", "I"], ["sym", "x"]], ["sym", "r"]],
        ]:
            x, r = (build(["sym", name], m) for name in ("x", "r"))
            arg = r * m.I - r * x
            if result == m.acoth(arg, evaluate=False):
                return good()
            if result == -m.acoth(-arg, evaluate=False):
                return bad("acoth-zero-reflection", x=0, r=0, difference="-I*pi")
        case [
            "sub",
            ["fn", "acoth", ["mul", ["int", n], ["sym", "c"]] as arg],
            [
                "sub",
                ["add", ["rat", 2, 3], ["const", "pi"]],
                ["fn", "besseli", ["int", 3], ["sym", "z"]] as offset,
            ],
        ] if n in (-7, -6):
            from just.fuzzing._fuzz_laurent_identity import check as same

            a, b = build(arg, m), build(offset, m)
            c, z = (build(["sym", name], m) for name in ("c", "z"))
            if not isinstance(result, m.Expr) or not result.free_symbols <= {c, z}:
                return None
            u, v, w = (m.Symbol(f"_hunt_{name}") for name in ("acoth", "bessel", "pi"))
            rest = v - w - m.Rational(2, 3)
            atoms = {b: v, m.pi: w}
            if same(
                m, u + rest, result.xreplace({**atoms, m.acoth(a, evaluate=False): u})
            ):
                return good()
            # At c=z=0, I_3(0)=0 and acoth(0)=I*pi/2.
            if same(
                m, -u + rest, result.xreplace({**atoms, m.acoth(-a, evaluate=False): u})
            ):
                return bad("acoth-zero-reflection", c=0, z=0, difference="-I*pi")
    return None


def simplify_acot_probe(m, build, desc, result):
    match desc:
        case ["fn", "tan", ["fn", "acoth", ["sub", ["sym", "y"], ["sym", "c"]] as arg]]:
            a = build(arg, m)
            if result == m.tan(m.acoth(a, evaluate=False), evaluate=False):
                return good()
            if result == -m.tan(m.acoth(-a, evaluate=False), evaluate=False):
                return bad(
                    "acoth-zero-reflection", y=1, c=1, difference="-2*I*tanh(pi/2)"
                )
        case ["fn", "tan", ["fn", "acoth", ["sub", ["sym", "y"], ["sym", "p"]] as arg]]:
            a = build(arg, m)
            if result == m.tan(m.acoth(a, evaluate=False), evaluate=False):
                return good()
            if result == -m.tan(m.acoth(-a, evaluate=False), evaluate=False):
                # tan(i*pi/2) = i*tanh(pi/2), with tanh(pi/2) > 0.
                return bad(
                    "acoth-zero-reflection", y=1, p=1, difference="-2*I*tanh(pi/2)"
                )
            return None
        case ["fn", "acot", ["neg", ["pow", ["sym", "x"], ["rat", n, 6]] as arg]] if (
            type(n) is int and -6 <= n < 0
        ):
            a = build(arg, m)
            if result == m.acot(-a, evaluate=False):
                return good()
            if result == -m.acot(a, evaluate=False):
                # The unrestricted x may be +oo, where the negative
                # rational power is zero and acot's oddness fails.
                return bad("acot-zero-reflection", x="oo", difference="-pi")
            return None
        case [
            "mul",
            ["fn", "sqrt", ["pow", ["sym", "k"], ["rat", n, 2]]],
            ["fn", "acot", ["div", ["sym", "c"], ["int", -1]] as arg],
        ] if n in (-1, 0, 2):
            k = build(["sym", "k"], m)
            # The exponents are -1/2, 0 or 1. Halving the inner
            # principal argument gives the principal square root.
            factor = k ** m.Rational(n, 4)
            rest, sign, witness = m.S.Zero, 1, {"k": 1, "c": 0}
        case [
            "add",
            [
                "neg",
                ["fn", "acot", ["sub", ["const", "EulerGamma"], ["sym", "z"]] as arg],
            ],
            [
                "add",
                [
                    "mul",
                    ["mul", ["const", "pi"], ["int", 6]],
                    ["pow", ["sym", "k"], ["rat", n, 2]],
                    ["sym", "y"],
                ],
                ["fn", "cos", ["pow", ["sym", "x"], ["rat", 1, 3]]],
                ["div", ["sym", "x"], ["div", ["const", "I"], ["int", 5]]],
            ] as offset,
        ] if n in (-1, -2):
            rest, factor, sign = build(offset, m), m.S.One, -1
            witness = {"z": "EulerGamma", "x": 0, "y": 0, "k": 1}
        case [
            "fn",
            "acot",
            [
                "div",
                ["mul", ["neg", ["sym", name]], ["sym", "x"]],
                ["fn", "Abs", ["sym", "k"]],
            ] as arg,
        ] if name in ("y", "z"):
            rest, factor, sign = m.S.Zero, m.S.One, 1
            witness = {name: 0, "x": 1, "k": 1}
        case _:
            return None
    a = build(arg, m)
    if result == rest + sign * factor * m.acot(a, evaluate=False):
        return good()
    if result == rest - sign * factor * m.acot(-a, evaluate=False):
        return bad(
            "acot-zero-reflection", **witness, difference="-pi" if sign == 1 else "pi"
        )
    return None


def check_primitive(m, desc, result):
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "fn",
            "acot",
            ["add", ["div", ["sym", "k"], ["const", "I"]], ["sym", "n"]] as arg,
        ]:
            a = build(arg, m)
            x = m.Symbol("x")
            # Re(a)=n<0, so a cannot vanish. The principal acot
            # reflection is valid throughout this parameter domain.
            if result in (
                x * m.acot(a, evaluate=False),
                -x * m.acot(-a, evaluate=False),
            ):
                return good()
        case [
            "sub",
            ["div", ["fn", "cot", ["sym", "p"]], ["add", ["sym", "x"], ["int", -2]]],
            ["fn", "Abs", ["pow", ["int", k], ["int", 4]]],
        ] if k in (-7, -9):
            x, p = (build(["sym", name], m) for name in ("x", "p"))
            # On each regular branch d Log(x-2)/dx = 1/(x-2).
            if result == m.cot(p) * m.log(x - 2) - k**4 * x:
                return good()
        case [
            "fn",
            "acot",
            ["add", ["div", ["sym", "k"], ["const", "I"]], ["sym", "z"]] as arg,
        ]:
            a = build(arg, m)
            x = m.Symbol("x")
            if result == x * m.acot(a, evaluate=False):
                return good()
            if result == -x * m.acot(-a, evaluate=False):
                # k=z=0 gives the constant integrand pi/2. The reflected
                # primitive has derivative -pi/2 at every x.
                return bad("acot-zero-primitive", k=0, z=0, derivative_difference="-pi")
    return None


def check_derivative(m, desc, variable, result):
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "pow",
            [
                "add",
                ["pow", ["sym", "p"], ["int", n]],
                ["add", ["int", 12], ["sym", "A"]],
                ["fn", "Abs", ["sym", "y"]],
            ] as base,
            ["rat", sign, 2],
        ] if variable == "y" and n in (2, 3) and sign in (-1, 1):
            y = build(["sym", "y"], m)
            w = build(base, m)
            power = m.Rational(sign, 2)
            a, b = m.re(y), m.im(y)
            speed = a * m.Derivative(a, y, evaluate=False) + b * m.Derivative(
                b, y, evaluate=False
            )
            # Along a differentiable real-parameter path, d|y| is
            # (Re(y)*dRe(y)+Im(y)*dIm(y))/|y| for y != 0. The formal
            # derivative factors of re/im encode those path velocities.
            # This is not a claim of complex differentiability of Abs.
            # The varying term in w is central, so the analytic power
            # rule applies on every regular operator branch.
            explicit = m.Mul(power, speed, m.sign(y) / y, w ** (power - 1))
            if result in (m.Derivative(w**power, y, evaluate=False), explicit):
                return {**good(), "scope": "regular-real-path-derivative"}

        case ["pow", ["sym", "B"], ["sym", "x"]] if variable == "x":
            b, x = (build(["sym", name], m) for name in ("B", "x"))
            # On the domain of the chosen logarithm B**x is
            # exp(x*Log(B)). Log(B) commutes with its own exponential.
            if result in (m.Derivative(b**x, x, evaluate=False), b**x * m.log(b)):
                return {**good(), "scope": "regular-central-shift-derivative"}
        case [
            "fn",
            "cbrt",
            [
                "mul",
                [
                    "mul",
                    ["fn", "sqrt", ["int", 12]],
                    ["mul", ["int", 10], ["int", 100], ["sym", "A"]],
                ],
                [
                    "add",
                    ["fn", "bessely", ["int", 1], ["int", n]],
                    ["fn", "cos", ["int", -1]],
                ],
                ["add", ["sym", "x"], ["mul", ["sym", "x"], ["sym", "z"], ["int", -2]]],
            ],
        ] if variable == "x" and n in (1, 2):
            x, z = (build(["sym", name], m) for name in ("x", "z"))
            expr = build(desc, m)
            coefficient, power = expr.as_independent(x, as_Add=False)
            if not power.is_Pow or power.exp != m.Rational(1, 3):
                return None
            slope = 1 - 2 * z
            # In a neighborhood of a regular nonzero x, with a fixed
            # branch and fixed z, the base satisfies w'=w/x. This
            # uses no multiplicative split of a principal power.
            explicit = (coefficient / 3) * power * slope / (x - 2 * x * z)
            if result in (
                coefficient * m.Derivative(power, x, evaluate=False),
                explicit,
            ):
                return {**good(), "scope": "regular-central-shift-derivative"}

        case [
            "add",
            [
                "fn",
                "log",
                ["add", ["add", ["sym", "x"], ["sym", "y"]], ["int", shift]],
                ["add", ["int", -2], ["div", ["int", scale], ["sym", "p"]]],
            ],
            [
                "pow",
                [
                    "add",
                    ["neg", ["sym", "x"]],
                    ["fn", "loggamma", ["sym", "x"]],
                    ["sym", "B"],
                ],
                ["rat", 1, 2],
            ],
        ] if variable == "x" and shift in (2, 4) and scale in (4, 6):
            x, y, p, b = (build(["sym", name], m) for name in ("x", "y", "p", "B"))
            w = b + m.loggamma(x) - x
            ordinary = 1 / ((x + y + shift) * m.log(-2 + scale / p))
            rate = (m.polygamma(0, x) - 1) / 2
            # The varying part of w is a scalar multiple of the
            # identity. On a regular analytic branch it commutes with
            # w, so the scalar square-root differentiation applies.
            if result in (
                ordinary + m.Derivative(m.sqrt(w), x, evaluate=False),
                ordinary + rate * w ** (-m.S.Half),
                ordinary + (m.polygamma(0, x) / 2 - m.S.Half) * w ** (-m.S.Half),
            ):
                return {**good(), "scope": "regular-central-shift-derivative"}

        case [
            "fn",
            "acoth",
            [
                "add",
                ["div", ["fn", "cos", ["sym", "x"]], ["neg", ["sym", "y"]]],
                [
                    "add",
                    ["mul", ["sym", "p"], ["rat", n, 2]],
                    ["sub", ["sym", "x"], ["sym", "x"]],
                ],
            ],
        ] if variable == "x" and n in (-2, -1):
            x, y, p = (build(["sym", name], m) for name in ("x", "y", "p"))
            a = m.Rational(n, 2) * p - m.cos(x) / y
            # On the regular differentiability domain, the chain rule
            # gives a'/(1-a**2). The two denominator trees differ only
            # by the sign of the squared expression.
            if any(result == (m.sin(x) / y) / (1 - z**2) for z in (a, -a)):
                return good()
    return None


def check(m, desc, result):
    from just.fuzzing._fuzz_gen import build

    try:
        if (proof := simplify_acot_probe(m, build, desc, result)) is not None:
            return proof
        if (proof := factor_probe(m, build, desc, result)) is not None:
            return proof
        if (proof := powsimp_probe(m, build, desc, result)) is not None:
            return proof
        if (proof := trigsimp_probe(m, build, desc, result)) is not None:
            return proof
        if (proof := apart_probe(m, build, desc, result)) is not None:
            return proof
        if (probe := quotient_probe(desc)) is not None:
            arg, divisor, witness, difference = probe
            z, d = build(arg, m), build(divisor, m)
            if result == m.acoth(z, evaluate=False) / d:
                return good()
            if result == -m.acoth(-z, evaluate=False) / d:
                return bad("acoth-zero-reflection", **witness, difference=difference)
            return None
        if (proof := acot_product(m, build, desc, result)) is not None:
            return proof
        offset = m.S.Zero
        match desc:
            case ["sub", left, ["float", literal, precision]]:
                Q(literal)  # finite real offset; never a branch term
                offset = build(["float", literal, precision], m)
                desc = left
        rest = m.S.Zero
        match desc:
            case [
                "add",
                ["fn", "Abs", ["sym", "x"]] as absolute,
                term,
                ["pow", ["sym", "p"], ["sym", "p"]] as power,
            ]:
                rest = build(["add", absolute, power], m)
                desc = term
        match desc:
            case ["fn", "acoth", ["sub", ["sym", other], ["sym", "x"]] as arg] if (
                other in ("y", "z")
            ):
                z = build(arg, m)
            case _:
                return None
        # Compare the actual captured tree. Rebuilding the input eagerly
        # would repeat upstream's error before the oracle could see it.
        if result == rest + m.acoth(z, evaluate=False) - offset:
            return good()
        if result == rest - m.acoth(-z, evaluate=False) - offset:
            # x=y=0 and p=1 keep the common offset finite. The specified
            # value is acoth(0)=i*pi/2, not its negative.
            return bad(
                "acoth-zero-reflection", x=0, **{other: 0}, p=1, difference="-I*pi"
            )
    except (TypeError, ValueError, ZeroDivisionError):
        pass
    return None


def check_approximation(m, desc, result, *, digits=None):
    """Check numeric evaluation that leaves a symbolic cotangent carrier."""
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "mul",
            [
                "fn",
                "acot",
                [
                    "div",
                    ["div", ["rat", scale_num, 6], ["sym", "x"]],
                    ["mul", ["sym", "y"], ["rat", 2, 3]],
                ],
            ],
            [
                "neg",
                [
                    "add",
                    ["fn", "sin", ["rat", numerator, 4]],
                    ["fn", "sqrt", ["sym", "r"]],
                    ["add", ["sym", "y"], ["sym", "x"]],
                ],
            ],
            [
                "sub",
                [
                    "add",
                    ["mul", ["int", 2], ["float", "3.14159", 60], ["sym", "z"]],
                    ["add", ["float", "2.0e+10", 60], ["int", -1]],
                ],
                ["add", ["sym", "x"], ["div", ["rat", 1, 2], ["sym", "c"]]],
            ],
        ] if numerator in (2, 3) and scale_num in (-5, -6):
            x, y, r, z, c = (build(["sym", name], m) for name in "xyrzc")

            def stored(text):
                return m.Float(text, precision=10)

            first = (
                -x
                - y
                - r ** stored("0.5")
                - stored("0.681640625" if numerator == 3 else "0.4794921875")
            )
            second = (
                stored("19998441472") - x + stored("6.28125") * z - stored("0.5") / c
            )
            reflected = -m.acot(m.Rational(-scale_num, 4) / (x * y), evaluate=False)
            if result == first * second * reflected:
                # At x=r=c=1, y=+oo, z=0, the two prefactors
                # have signs (-,+), independently of their rounding.
                # The original acot(0) is +pi/2, not -pi/2.
                return bad(
                    "evalf-reflects-acot-at-infinite-denominator",
                    x=1,
                    r=1,
                    c=1,
                    y="oo",
                    z=0,
                    expected="-oo",
                    returned="oo",
                )
            original = m.acot(m.Rational(scale_num, 4) / (x * y), evaluate=False)
            if digits == 2 and result == first * second * original:
                from math import factorial

                from just.fuzzing._wigner_certificates import dyadic

                def rounds_to(lo, hi, value, half_ulp):
                    return value - half_ulp < lo <= hi < value + half_ulp

                t = Q(numerator, 4)
                # Alternating sine series bounds on [1/2, 3/4].
                terms = [
                    (-1) ** j * t ** (2 * j + 1) / factorial(2 * j + 1)
                    for j in range(5)
                ]
                sine = Q(349, 512) if numerator == 3 else Q(491, 1024)
                radius = Q(1, 2048 if numerator == 3 else 4096)
                slope = 2 * dyadic(build(["float", "3.14159", 60], m))
                intercept = dyadic(build(["float", "2.0e+10", 60], m)) - 1
                if (
                    rounds_to(sum(terms[:-1]), sum(terms), sine, radius)
                    and rounds_to(slope, slope, Q(201, 32), Q(1, 256))
                    and rounds_to(intercept, intercept, Q(19998441472), Q(2) ** 24)
                ):
                    # No symbolic reassociation is needed; 0.5 is
                    # exactly dyadic in the coefficient and exponent.
                    return {
                        **good(),
                        "scope": "symbolic-evalf-rounded-coefficients-10-bit",
                    }
            return None

        case [
            "fn",
            "acoth",
            ["mul", ["sym", "x"], ["rat", a, b], ["float", "3.14159", 5]] as arg,
        ] if Q(a, b) < 0:
            value = build(arg, m)
            # Keep the stored coefficient, not its abbreviated display.
            if result == m.acoth(value, evaluate=False):
                return good()
            if result == -m.acoth(-value, evaluate=False):
                return bad("acoth-zero-reflection-in-evalf", x=0, difference="-I*pi")
        case [
            "fn",
            "acoth",
            [
                "fn",
                "tan",
                [
                    "mul",
                    ["neg", ["float", "0.5", None]],
                    ["mul", ["int", scale], ["sym", "r"]],
                ],
            ],
        ] if scale in (1, 3):
            r = build(["sym", "r"], m)
            value = -m.tan(m.Float("0.5" if scale == 1 else "1.5") * r)
            if result == m.acoth(value, evaluate=False):
                return good()
            if result == -m.acoth(-value, evaluate=False):
                return bad("acoth-zero-reflection-in-evalf", r=0, difference="-I*pi")
        case [
            "add",
            [
                "fn",
                "legendre",
                ["div", ["sym", "x"], ["int", 100]],
                ["mul", ["int", degree], ["int", 2]],
            ] as poly,
            [
                "fn",
                "acot",
                ["mul", ["int", -2], ["float", "3.14159", None], ["sym", "z"]] as arg,
            ],
        ] if degree in (2, 3):
            rest, value = build(poly, m), build(arg, m)
            if result == rest + m.acot(value, evaluate=False):
                return good()
            if result == rest - m.acot(-value, evaluate=False):
                # P_1(2*n)=2*n and z=0 annihilates the finite scale.
                return bad("acot-zero-reflection-in-N", x=100, z=0, difference="-pi")
        case ["fn", "acoth", ["mul", ["sym", "e"], ["const", "I"]]]:
            e = build(["sym", "e"], m)
            if result == m.acoth(m.I * e, evaluate=False):
                return good()
            if result == -m.I * m.acot(e, evaluate=False):
                # Zero is an even integer; at this point the imaginary-axis
                # rewrite gives the opposite prescribed principal value.
                return bad("acoth-imaginary-axis-at-zero", e=0, difference="-I*pi")
        case [
            "mul",
            [
                "fn",
                "acot",
                [
                    "fn",
                    "Mod",
                    ["sub", ["int", k], ["sym", "x"]],
                    ["sub", ["sym", "z"], ["sym", "p"]],
                ],
            ],
            ["int", -1],
        ]:
            x, z, p = (build(["sym", name], m) for name in ("x", "z", "p"))
            # Negating both operands negates the modulo: the quotient
            # whose floor is taken doesn't change.
            t = m.Mod(x - k, p - z)
            if result == -m.acot(-t, evaluate=False):
                return good()
            if result == m.acot(t, evaluate=False):
                return bad(
                    "acot-modulo-zero-reflection", x=k, z=0, p=1, difference="pi"
                )
        case [
            "pow",
            [
                "neg",
                ["sub", ["fn", "Heaviside", ["int", h]], ["fn", "gamma", ["int", 4]]],
            ],
            [
                "mul",
                ["fn", "acoth", ["mul", ["sym", "r"], ["sym", "r"], ["int", -1]]],
                ["int", 3],
            ],
        ] if h in (3, 4):
            if not isinstance(result, m.Pow):
                return None
            from just.fuzzing._wigner_certificates import dyadic

            factors = m.Mul.make_args(result.exp)
            scales = [factor for factor in factors if factor.is_Float]
            if (
                not result.base.is_Float
                or dyadic(result.base) != 5
                or len(scales) != 1
                or abs(dyadic(scales[0])) != 3
            ):
                return None
            r = build(["sym", "r"], m)
            if result.exp == abs(scales[0]) * m.acoth(-(r**2), evaluate=False):
                return good()
            if result.exp == -abs(scales[0]) * m.acoth(r**2, evaluate=False):
                # At zero the two powers have quotient exp(-3*i*pi*log(5)).
                # e<3 gives e**(4/3)<3**(4/3)<5; e**2>5 by the exponential
                # series. Therefore 3*log(5) lies strictly between 4 and 6.
                return bad(
                    "acoth-zero-reflection-in-power",
                    r=0,
                    ratio="exp(-3*I*pi*log(5)) != 1",
                )
        case _:
            return None
    return None


def check_constant_limit(m, desc, variable, result):
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "mul",
            [
                "add",
                [
                    "add",
                    ["mul", ["sym", "y"], ["rat", 7, 3]],
                    ["add", ["const", "E"], ["sym", "k"]],
                ],
                ["fn", "acot", ["neg", ["sym", "c"]]],
                ["const", "zoo"],
            ],
            ["fn", "sin", ["fn", "tan", ["rat", n, 3]]],
            [
                "add",
                ["fn", "log", ["fn", "exp", ["sym", "r"]]],
                ["fn", "sqrt", ["fn", "Abs", ["sym", "m"]]],
            ],
        ] if variable == "x" and n in (1, 2):
            y, c, r, j = (build(["sym", name], m) for name in ("y", "c", "r", "m"))
            scale = (r + m.sqrt(j)) * m.sin(m.tan(m.Rational(n, 3)))
            common = m.zoo + 7 * y / 3
            if result in (
                scale * (common + m.acot(-c, evaluate=False)),
                scale * (common - m.acot(c, evaluate=False)),
            ):
                # The expression is independent of x. At finite
                # parameters away from cotangent poles, the additive
                # complex infinity absorbs either finite cotangent.
                # 0<n/3<pi/4 makes the sine factor strictly positive.
                # A zero r+sqrt(j) is undefined in both forms.
                return {**good(), "scope": "requested-limit-germ"}

        case [
            "fn",
            "acoth",
            ["mul", ["sub", ["rat", a, b], ["int", k]], ["sym", "z"]] as arg,
        ] if variable == "x" and Q(a, b) < k:
            value = build(arg, m)
            if result == m.acoth(value, evaluate=False):
                return good()
            if result == -m.acoth(-value, evaluate=False):
                # The expression is independent of the approach variable;
                # at z=0 the constant value is the principal acoth(0).
                return bad("constant-acoth-limit-reflection", z=0, difference="-I*pi")
    return None


def check_expand(m, desc, result):
    """Compare expansion of an inert cotangent, including its value at zero."""
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "fn",
            "acot",
            ["mul", ["int", 5], ["fn", "zeta", ["sym", "y"], ["int", a]], ["int", -1]],
        ] if a in (-1, -2):
            z = 5 * m.zeta(build(["sym", "y"], m), a)
            # The literal zeta(s, a) for a negative integral shift has finite
            # values at nonpositive integers s. At s=1 it is zoo (both
            # acots are zero); at +oo it is one. Nonintegral orders at
            # this shift are undefined, not a separate analytic continuation.
            # Let n=1-s and q=-a. B_n(-q)=B_n(0)-n*sum((-j)**(n-1),j=1..q).
            # For odd n>1 the correction is strictly negative. For even n
            # von Staudt–Clausen gives B_n(0) an even reduced denominator,
            # so an integer translation cannot cancel it. For n=1 it is
            # -q-1/2. Thus no defined finite value hits acot's zero exception.
            if result in (m.acot(-z, evaluate=False), -m.acot(z, evaluate=False)):
                return {**good(), "scope": "regular-expansion"}
            return None
        case [
            "pow",
            [
                "pow",
                ["fn", "acot", ["sub", ["int", -2], ["sym", "c"]]],
                ["pow", ["fn", "Abs", ["sym", "e"]], ["fn", "exp", ["int", 2]]],
            ],
            [
                "add",
                ["int", -2],
                [
                    "sub",
                    ["pow", ["rat", j, 3], ["int", 3]],
                    ["fn", "elliptic_k", ["sym", "x"]],
                ],
            ],
        ] if j in (0, 1):
            c, e, x = (build(["sym", name], m) for name in ("c", "e", "x"))
            a, exponent = -2 - c, m.Abs(e) ** m.exp(2)
            outer = m.Rational(j**3, 27) - 2 - m.elliptic_k(x)
            if result == (m.acot(a, evaluate=False) ** exponent) ** outer:
                return good()
            if result == ((-m.acot(-a, evaluate=False)) ** exponent) ** outer:
                from just.referee._referee import arb, precision

                # At c=-2, e=2, x=0 the correct answer is positive.
                # The reflected inner power has principal phase pi*(T-168).
                # Multiplying by the outer exponent gives a phase in (pi, 2*pi).
                with precision(192):
                    t = (arb(2).log() * arb(2).exp()).exp() - 168
                    phase_ratio = t * (arb(j**3) / 27 - 2 - arb.pi() / 2)
                    if -1 < t < 0 and 1 < phase_ratio < 2:
                        return bad(
                            "acot-zero-after-nested-principal-powers",
                            c=-2,
                            e=2,
                            x=0,
                            expected="positive real",
                            returned="negative imaginary part",
                        )
            return None
        case [
            "fn",
            "acoth",
            [
                "add",
                ["sym", "p"],
                [
                    "sub",
                    ["const", "zoo"],
                    ["add", ["const", "E"], ["sym", "y"], ["rat", j, 2]],
                ],
            ],
        ] if j in (-1, 1):
            y = build(["sym", "y"], m)
            # Every finite y gives zoo on both sides of the reflection;
            # acoth tends to zero at directionless infinity. Nonfinite
            # shifts of zoo do not supply additional defined points.
            if result in (
                m.acoth(m.zoo - y, evaluate=False),
                -m.acoth(m.zoo + y, evaluate=False),
            ):
                return {**good(), "scope": "regular-expansion"}
            return None
        case ["fn", "acoth", ["sub", ["int", k], ["sym", "r"]] as arg]:
            fn, witness = m.acoth, {"r": k}
        case ["fn", "acot", ["mul", ["sym", "y"], ["int", k]] as arg] if k < 0:
            fn, witness = m.acot, {"y": 0}
        case [
            "fn",
            "acoth",
            [
                "sub",
                ["fn", "log", ["add", ["int", k], ["sym", "x"]]],
                [
                    "pow",
                    ["pow", ["sym", "p"], ["rat", 1, 2]],
                    ["mul", ["int", 2], ["rat", 1, 3], ["sym", "k"]],
                ],
            ] as arg,
        ]:
            fn, witness = m.acoth, {"x": f"E-({k})", "p": 1, "k": 0}
        case [
            "fn",
            "ceiling",
            [
                "fn",
                "acot",
                [
                    "div",
                    ["sub", ["const", "pi"], ["sym", name]],
                    ["add", ["sym", first], ["sym", "z"], ["sym", second]],
                ],
            ],
        ] if name in ("r", "n") and name == first == second:
            r, z = (build(["sym", symbol], m) for symbol in (name, "z"))
            value = m.pi / (2 * r + z) - r / (2 * r + z)
            if result == m.ceiling(m.acot(value, evaluate=False)):
                return good()
            if result == m.ceiling(-m.acot(-value, evaluate=False)):
                return bad(
                    "acot-zero-reflection-in-ceiling",
                    # For negative n, z=+oo is an admissible
                    # specialization and forces both terms to zero.
                    **({"r": "pi", "z": 0} if name == "r" else {"n": -1, "z": "oo"}),
                    expected=2,
                    returned=-1,
                )
            return None
        case [
            "add",
            ["fn", "acot", ["sub", ["int", k], ["sym", "x"]] as arg],
            ["sym", "y"],
        ]:
            y = build(["sym", "y"], m)
            value = build(arg, m)
            if result == y + m.acot(value, evaluate=False):
                return good()
            if result == y - m.acot(-value, evaluate=False):
                return bad("acot-zero-reflection-in-sum", x=k, y=0, difference="-pi")
            return None
        case [
            "div",
            [
                "fn",
                "acoth",
                ["mul", ["int", -1], ["sym", "x"], ["float", "2.0e+10", None]] as arg,
            ],
            [
                "mul",
                ["fn", "Abs", ["int", 1]],
                ["add", ["sym", "o"], ["float", "3.14159", 5], ["sym", "m"]],
            ] as divisor,
        ]:
            value, denominator = build(arg, m), build(divisor, m)
            if result == m.acoth(value, evaluate=False) / denominator:
                return good()
            if result == -m.acoth(-value, evaluate=False) / denominator:
                return bad(
                    "acoth-zero-reflection-in-quotient",
                    x=0,
                    o=1,
                    m=0,
                    difference="-I*pi/(1 + stored Float('3.14159', 5))",
                )
            return None
        case [
            "mul",
            ["fn", "sin", ["fn", "acoth", ["sub", ["const", "pi"], ["sym", "x"]]]],
            [
                "div",
                [
                    "pow",
                    ["int", -2],
                    ["add", ["sym", "x"], ["float", "1.0", 30], ["sym", "w"]],
                ],
                ["pow", ["mul", ["sym", "x"], ["int", -2]], ["int", n]],
            ],
        ] if n in (0, 2):
            x, w = (build(["sym", name], m) for name in ("x", "w"))
            base = m.Integer(-2)
            coeff = -m.Float(2, 30) / 2**n * base**w * base**x / x**n
            value = m.pi - x
            if result == coeff * m.sin(m.acoth(value, evaluate=False)):
                return good()
            if result == -coeff * m.sin(m.acoth(-value, evaluate=False)):
                # At x=pi, w=1 the coefficient is finite and nonzero.
                # sin(+i*pi/2) and sin(-i*pi/2) are opposites, not zero.
                return bad(
                    "acoth-zero-reflection-in-sine",
                    x="pi",
                    w=1,
                    expected="coefficient * I*sinh(pi/2)",
                    returned="-coefficient * I*sinh(pi/2)",
                )
            return None
        case _:
            return None
    value = build(arg, m)
    if result == fn(value, evaluate=False):
        return good()
    if result == -fn(-value, evaluate=False):
        return bad(
            "inverse-cotangent-zero-reflection-in-expand",
            **witness,
            difference="-pi" if fn == m.acot else "-I*pi",
        )
    return None


def check_substitution(m, op, desc, arg, result):
    """Known substitutions on inert inputs, before a constructor reflects zero."""
    from just.fuzzing._fuzz_gen import build

    def symbol(name):
        return build(["sym", name], m)

    def classify(fn, a, witness, wrap=lambda x: x):
        if result == wrap(fn(a, evaluate=False)):
            return good()
        if result == wrap(-fn(-a, evaluate=False)):
            return bad("inverse-cotangent-zero-after-substitution", **witness)
        return None

    match (op, desc, arg):
        case (
            "subs",
            ["fn", "acot", ["neg", ["sym", "r"]]],
            [["sym", "n"], ["int", 2]],
        ):
            # n is absent, so the original zero fiber survives substitution.
            return classify(m.acot, -symbol("r"), {"r": 0, "difference": "-pi"})
        case (
            "xreplace",
            [
                "fn",
                "acot",
                [
                    "sub",
                    [
                        "pow",
                        ["add", ["int", 100], ["int", -1]],
                        ["add", ["float", "2.0e+10", 30], ["int", 1], ["rat", n, 2]],
                    ] as literal,
                    [
                        "add",
                        ["add", ["sym", "y"], ["sym", "e"], ["sym", "x"]],
                        [
                            "pw",
                            ["sym", "x"],
                            ["rel", "Lt", ["sym", "p"], ["sym", "p"]],
                            ["sym", "y"],
                        ],
                        ["sym", "x"],
                    ],
                ],
            ],
            [["sym", "x"], ["int", 1]],
        ) if n in (-1, 0):
            c = build(literal, m)
            if not c.is_Float:
                return None
            sign, mantissa, exponent, _ = c._mpf_
            if sign or not mantissa or exponent <= c._prec + 3:
                return None
            # Strict p<p is false. Replacing x by 1 adds -2 to
            # the Float intercept. Even at a binade boundary this is
            # less than half a Float ulp, so it leaves c unchanged.
            # Treat c as a stored dyadic; do not expand its huge exponent.
            a = c - 2 * symbol("y") - symbol("e")
            proof = classify(
                m.acot,
                a,
                {"e": 0, "y": "stored Float intercept / 2", "difference": "-pi"},
            )
            if proof is not None and proof["kind"] != "refuted":
                return {**proof, "scope": "xreplace-at-stored-float-precision"}
            return proof

        case (
            "subs",
            [
                "fn",
                "acoth",
                [
                    "sub",
                    [
                        "mul",
                        ["fn", "csch", ["sym", "x"]],
                        ["fn", "acoth", ["sym", "k"]],
                    ],
                    [
                        "pow",
                        ["mul", ["int", n], ["sym", "p"]],
                        ["fn", "Si", ["int", 10]],
                    ] as power,
                ],
            ],
            [["sym", "x"], ["mul", ["int", 12], ["float", "1e-20", 60]] as point],
        ) if n in (-7, -6):
            from math import factorial

            k = symbol("k")
            scale = m.csch(build(point, m))
            value = scale * m.acoth(k) - build(power, m)
            if result not in (
                m.acoth(value, evaluate=False),
                -m.acoth(-value, evaluate=False),
            ):
                return None
            # Consecutive truncations bracket Si(10): the terms
            # decrease from the first omitted term onward.
            terms = [
                Q((-1) ** j * 10 ** (2 * j + 1), (2 * j + 1) * factorial(2 * j + 1))
                for j in range(15)
            ]
            if not 1 < sum(terms[:-1]) < sum(terms) < 2:
                return None
            # The negative-base power therefore has strictly negative
            # imaginary part. The other term is real for finite integer
            # |k|>1 and positive imaginary at k=0; k=±1 are poles.
            # The outer argument cannot be zero on the regular domain,
            # so the two principal-log terms may be swapped safely.
            return {**good(), "scope": "regular-substitution"}

        case (
            "subs",
            [
                "fn",
                "acoth",
                ["mul", ["sym", "x"], ["pow", ["const", "I"], ["int", -1]]],
            ],
            [["sym", "e"], ["int", 100]],
        ):
            x = symbol("x")
            # The substitution is a no-op. Both expressions use
            # (Log(1+I/x) - Log(1-I/x))/2 for x != 0 away from
            # the poles. The logs are separate, preserving the cuts.
            # At zero both give I*pi/2 by their specified values.
            if result in (
                m.acoth(-m.I * x, evaluate=False),
                m.I * m.acot(x, evaluate=False),
            ):
                return {**good(), "scope": "regular-substitution"}

        case (
            "subs",
            [
                "pw",
                ["sym", "x"],
                [
                    "rel",
                    "Lt",
                    [
                        "mul",
                        ["fn", "acot", ["neg", ["sym", "r"]]],
                        ["pow", ["int", 6], ["neg", ["sym", "m"]]],
                        ["int", 10],
                    ],
                    ["int", 1],
                ],
                [
                    "div",
                    ["pow", ["mul", ["int", n], ["sym", "y"]], ["int", 2]],
                    [
                        "add",
                        ["add", ["sym", "x"], ["sym", "x"]],
                        ["neg", ["float", "3.14159", 5]],
                        ["div", ["rat", 2, 3], ["const", "E"]],
                    ] as denom,
                ],
            ],
            [["sym", "y"], ["int", 2]],
        ) if n in (0, 2):
            x, r, k = map(symbol, ("x", "r", "m"))
            d = build(denom, m)
            bound = m.Rational(1, 10)
            common = ((2 * n) ** 2 / d, True)
            original = m.Piecewise(
                (x, 6 ** (-k) * m.acot(-r, evaluate=False) < bound), common
            )
            reflected = m.Piecewise(
                (x, 6 ** (-k) * m.acot(r, evaluate=False) > -bound), common
            )
            if result == original:
                return {**good(), "scope": "regular-substitution"}
            if result == reflected:
                # At r=m=0 the true acot(0) is pi/2, so the source
                # selects the default, unlike the reflected guard.
                # At x=1 the denominator is negative (Float(3.14159)>3,
                # and 2/(3e)<1), hence neither default equals 1.
                return bad(
                    "acot-zero-selects-wrong-piecewise-branch",
                    r=0,
                    m=0,
                    x=1,
                    expected="negative" if n else "0",
                    returned=1,
                )

        case (
            "subs",
            [
                "fn",
                "Min",
                ["fn", "acoth", ["fn", "acot", ["sub", ["int", offset], ["sym", "k"]]]],
                ["sub", ["neg", ["mul", ["sym", "z"], ["sym", "x"]]], ["sym", "y"]],
            ],
            [["sym", "x"], ["rat", -5, 6]],
        ) if -32 <= offset < 0:
            k, y, z = map(symbol, ("k", "y", "z"))
            a, other = offset - k, 5 * z / 6 - y

            def nested(t):
                return m.acoth(m.acot(t, evaluate=False), evaluate=False)

            if result == m.Min(other, nested(a), evaluate=False):
                return good()
            if result == m.Min(other, -nested(-a), evaluate=False):
                # At k=offset, y=-2, z=0 the branches are A and 2,
                # with A=log((pi+2)/(pi-2))/2 strictly between zero and 1:
                # pi>3 bounds the ratio by 5, and exp(2)>5.
                return bad(
                    "acot-zero-through-minimum",
                    k=offset,
                    y=-2,
                    z=0,
                    expected="acoth(pi/2)",
                    returned="-acoth(pi/2)",
                )
        case (
            "subs",
            [
                "sub",
                [
                    "pw",
                    ["sym", "y"],
                    ["rel", "Gt", ["add", ["int", bound], ["sym", "r"]], ["int", -1]],
                    ["fn", "Max", ["int", k], ["sym", "n"]],
                ],
                ["fn", "acoth", ["mul", ["sym", "x"], ["sym", "r"]]],
            ],
            [["sym", "x"], ["fn", "sin", ["int", -7]]],
        ) if bound == 18446744073709551617 and k in (-1, -3):
            y, r, n = map(symbol, ("y", "r", "n"))
            rest = m.Piecewise((y, r > -1 - bound), (m.Max(k, n, evaluate=False), True))
            return classify(
                m.acoth,
                -r * m.sin(7),
                {"r": 0, "y": 1, "n": -2, "difference": "I*pi"},
                lambda val: rest - val,
            )
        case (
            "subs",
            [
                "fn",
                "acoth",
                ["mul", ["sym", "x"], ["pow", ["const", "I"], ["int", -2]]],
            ],
            [["sym", "e"], ["int", 100]],
        ):
            return classify(m.acoth, -symbol("x"), {"x": 0, "difference": "-I*pi"})
        case (
            "xreplace",
            [
                "fn",
                "acot",
                [
                    "neg",
                    [
                        "fn",
                        "binomial",
                        ["fn", "sech", ["sym", "c"]],
                        ["add", ["sym", "r"], ["rat", numerator, 4]],
                    ],
                ],
            ],
            [["sym", "y"], ["rat", -1, 2]],
        ) if abs(numerator) <= 32:
            c, r = symbol("c"), symbol("r")
            # y is absent. At c=0 and r=2-offset, binomial(1,2)=0.
            a = -m.binomial(m.sech(c), r + m.Rational(numerator, 4))
            return classify(
                m.acot, a, {"c": 0, "r": str(2 - Q(numerator, 4)), "difference": "-pi"}
            )
        case (
            "subs",
            [
                "add",
                [
                    "mul",
                    [
                        "div",
                        ["mul", ["sym", "x"], ["sym", "z"]],
                        ["pow", ["sym", "e"], ["rat", 1, 3]],
                    ],
                    ["int", -2],
                ],
                [
                    "fn",
                    "acot",
                    [
                        "div",
                        ["add", ["sym", "r"], ["int", k], ["rat", 1, 3]],
                        ["mul", ["int", -1], ["sym", "z"]],
                    ],
                ],
            ],
            [["sym", "r"], ["int", 12]],
        ) if k in (1, 2):
            x, z, e = (symbol(name) for name in ("x", "z", "e"))
            common = -2 * x * z / e ** m.Rational(1, 3)
            a = (12 + k + m.Rational(1, 3)) / z
            # The pole z=0 is excluded. At every finite z in the
            # regular scalar domain, a is nonzero. The odd reflection
            # identity therefore does not touch acot's value at zero.
            if result in (
                common + m.acot(-a, evaluate=False),
                common - m.acot(a, evaluate=False),
            ):
                return {**good(), "scope": "regular-substitution"}
            return None
        case (
            "subs",
            [
                "pow",
                ["sym", "p"],
                ["fn", "acoth", ["sub", ["rat", a, 4], ["sym", "x"]]],
            ],
            [["sym", "p"], ["float", "0.5", None]],
        ) if a in (3, 5):
            # At argument zero the quotient of the two returned powers
            # is exp(I*pi*log(2)), not 1 since 0 < log(2) < 1.
            return classify(
                m.acoth,
                m.Rational(a, 4) - symbol("x"),
                {"x": str(Q(a, 4)), "ratio": "exp(I*pi*log(2)) != 1"},
                lambda v: m.Float("0.5") ** v,
            )
        case (
            "subs",
            ["fn", "acot", ["neg", ["sym", "r"]]],
            [["sym", "y"], ["int", 2]],
        ):
            return classify(m.acot, -symbol("r"), {"r": 0, "difference": "-pi"})
        case (
            "subs",
            [
                "fn",
                "acot",
                [
                    "div",
                    ["pow", ["sym", "x"], ["rat", k, 2]],
                    ["neg", ["mul", ["sym", "p"], ["sym", "k"]]],
                ],
            ],
            [["sym", "x"], ["add", ["sym", "x"], ["sym", "y"]]],
        ) if k in (1, 2):
            a = m.Mul(
                -1,
                (symbol("x") + symbol("y")) ** m.Rational(k, 2),
                symbol("p") ** -1,
                symbol("k") ** -1,
            )
            return classify(
                m.acot, a, {"x": 0, "y": 0, "p": 1, "k": 1, "difference": "-pi"}
            )
        case (
            "subs",
            [
                "matrix",
                2,
                2,
                [["int", k], ["int", 0], ["fn", "acoth", ["sym", "x"]], ["int", 2]],
            ],
            [["sym", "x"], ["sub", ["sym", "z"], ["sym", "x"]]],
        ) if k in (0, 1):
            return classify(
                m.acoth,
                symbol("z") - symbol("x"),
                {"x": 0, "z": 0, "entry": [1, 0], "difference": "-I*pi"},
                lambda v: m.Matrix([[k, 0], [v, 2]]),
            )
        case (
            "subs",
            [
                "fn",
                "acoth",
                [
                    "mul",
                    ["pow", ["sym", "r"], ["rat", 1, 2]],
                    ["rat", -1, 2],
                    ["sym", "n"],
                ] as a,
            ],
            [["sym", "o"], ["int", -1]],
        ):
            return classify(
                m.acoth, build(a, m), {"r": 0, "n": -1, "difference": "-I*pi"}
            )
        case (
            "xreplace",
            [
                "mul",
                ["fn", "acoth", ["sub", ["int", 2], ["sym", "m"]]],
                ["pow", ["add", ["sym", "w"], ["int", 1]], ["int", k]],
            ],
            [["sym", "q"], ["int", 2]],
        ) if k in (-2, -3):
            return classify(
                m.acoth,
                2 - symbol("m"),
                {"m": 2, "w": 1, "difference": f"-I*pi*2**({k})"},
                lambda v: v * (symbol("w") + 1) ** k,
            )
        case (
            "xreplace",
            [
                "div",
                ["fn", "acot", ["sub", ["sym", "r"], ["sym", "x"]]],
                ["neg", ["mul", ["sym", "k"], ["int", k]]],
            ],
            [["sym", "r"], ["rat", -1, 2]],
        ) if k in (9, 10):
            return classify(
                m.acot,
                -m.S.Half - symbol("x"),
                {"x": "-1/2", "k": 1, "difference": f"pi/{k}"},
                lambda v: -v / (k * symbol("k")),
            )
        case (
            "xreplace",
            ["fn", "acoth", ["neg", ["sym", "e"]]],
            [["sym", "r"], ["rat", -5, 6]],
        ):
            return classify(m.acoth, -symbol("e"), {"e": 0, "difference": "-I*pi"})
        case _:
            return None


def check_collect(m, desc, result):
    from math import comb
    from just.fuzzing._fuzz_gen import build

    def sym(name):
        return build(["sym", name], m)

    match desc:
        case [
            "fn",
            "acoth",
            [
                "mul",
                ["fn", "tan", ["float", "2.0e+10", None]],
                ["add", ["rat", n, 2], ["sym", "x"], ["sym", "z"]],
            ],
        ] if n in (1, 3):
            from just.fuzzing._wigner_certificates import dyadic

            x, z = sym("x"), sym("z")
            # Collection sees the expanded affine input, including the
            # rounded intercept. Read its stored dyadic to find the exact
            # zero; -n/2 need not be that zero after multiplying by n/2.
            c = m.tan(m.Float("2.0e+10"))
            h = c * m.Rational(n, 2)
            if not isinstance(c, m.Float) or not isinstance(h, m.Float) or not c:
                return None
            if any(abs(value._mpf_[2]) > 128 for value in (c, h)):
                return None
            witness = -dyadic(h) / dyadic(c)
            a = c * x + c * z + h
            if result == m.acoth(a, evaluate=False):
                return good()
            if result == -m.acoth(-a, evaluate=False):
                return bad(
                    "acoth-zero-after-collect", x=str(witness), z=0, difference="-I*pi"
                )
        case ["mul", ["fn", "acoth", ["sub", ["int", k], ["sym", "k"]]], ["sym", "o"]]:
            a = k - sym("k")
            o = sym("o")
            if result == o * m.acoth(a, evaluate=False):
                return good()
            if result == -o * m.acoth(-a, evaluate=False):
                return bad("acoth-zero-after-collect", k=k, o=1, difference="-I*pi")
        case [
            "fn",
            "acot",
            [
                "pow",
                [
                    "mul",
                    ["sub", ["rat", k, 3], ["sym", "x"]],
                    ["add", ["sym", "n"], ["sym", "c"]],
                    ["int", 4],
                ],
                ["int", 3],
            ],
        ]:
            x, n, c = (sym(name) for name in ("x", "n", "c"))
            root = m.Rational(k, 3)
            # Exact product of the two cubics, without collect or expand.
            a = m.Add(
                *(
                    64
                    * comb(3, i)
                    * comb(3, j)
                    * (-x) ** i
                    * root ** (3 - i)
                    * n**j
                    * c ** (3 - j)
                    for i in range(4)
                    for j in range(4)
                )
            )
            if result == m.acot(a, evaluate=False):
                return good()
            if result == -m.acot(-a, evaluate=False):
                return bad(
                    "acot-zero-after-collect",
                    x=str(Q(k, 3)),
                    n=-1,
                    c=0,
                    difference="-pi",
                )
        case [
            "fn",
            "cbrt",
            [
                "fn",
                "acoth",
                [
                    "mul",
                    ["mul", ["sym", "z"], ["int", -1]],
                    ["div", ["int", k], ["int", 4]],
                ],
            ],
        ] if k in (5, 6):
            a = -m.Rational(k, 4) * sym("z")
            exponent = m.Rational(1, 3)
            if result == m.acoth(a, evaluate=False) ** exponent:
                return good()
            if result == (-m.acoth(-a, evaluate=False)) ** exponent:
                # At z=0 the two principal cube roots have arguments
                # pi/6 and -pi/6 and the same strictly positive modulus.
                return bad(
                    "acoth-zero-inside-collected-cube-root",
                    z=0,
                    expected_phase="pi/6",
                    returned_phase="-pi/6",
                )
    return None


def check_args(m, desc, result):
    """Check the value of the constructor tree exposed by the args probe."""
    from just.fuzzing._fuzz_gen import build

    def signature(expr):
        return [expr.func.__name__, [m.srepr(a) for a in expr.args]]

    match desc:
        case [
            "fn",
            "erfi",
            ["fn", "acoth", ["neg", ["mul", ["int", 2], ["sym", "x"]]]],
        ]:
            x = build(["sym", "x"], m)
            if result == signature(m.erfi(m.acoth(-2 * x, evaluate=False))):
                return good()
            if result == signature(-m.erfi(m.acoth(2 * x, evaluate=False))):
                # erfi(i*t)=i*erf(t), nonzero for t=pi/2.
                return bad(
                    "erfi-acoth-reflection-at-zero", x=0, difference="-2*I*erf(pi/2)"
                )
        case ["fn", "gamma", ["fn", "acoth", ["neg", ["sym", ("r" | "c") as name]]]]:
            r = build(["sym", name], m)
            if result == signature(m.gamma(m.acoth(-r, evaluate=False))):
                return good()
            if result == signature(m.gamma(-m.acoth(r, evaluate=False))):
                # At r=0, compare Gamma(i*a) and Gamma(-i*a), a=pi/2.
                # The Weierstrass phase of Gamma(1+i*a) is
                # -gamma*a + sum(a/n-atan(a/n)). It is > -a since
                # gamma<1 and each summand is positive. It is < a
                # since the n=1 term is <a, the tail <= a^3/12,
                # and gamma>1/4>a^2/12. Thus Gamma(1+i*a) has positive
                # real part and the recurrence/conjugation give opposite
                # nonzero imaginary parts at ±i*a.
                return bad(
                    "gamma-acoth-reflection-at-zero",
                    **{name: 0},
                    expected_imaginary_sign=-1,
                    returned_imaginary_sign=1,
                )
        case [
            "fn",
            "atan2",
            [
                "fn",
                "Max",
                ["sym", "z"],
                [
                    "sub",
                    ["pow", ["sym", "y"], ["int", 4]],
                    ["mul", ["sym", "k"], ["sym", "q"]],
                ],
            ] as top,
            ["fn", "acot", ["neg", ["pow", ["sym", "k"], ["rat", n, 3]] as power]],
        ] if n in (1, 3):
            a, b = build(top, m), build(power, m)
            if result == signature(m.atan2(a, m.acot(-b, evaluate=False))):
                return good()
            if result == signature(m.atan2(a, -m.acot(b, evaluate=False))):
                # At these values the first argument is 1; changing
                # the sign of the second crosses the vertical axis.
                return bad(
                    "atan2-acot-reflection-at-zero",
                    k=0,
                    y=1,
                    z=0,
                    q=1,
                    expected_quadrant=1,
                    returned_quadrant=2,
                )
        case [
            "fn",
            "acot",
            [
                "sub",
                [
                    "fn",
                    "assoc_legendre_1",
                    ["neg", ["int", degree]],
                    ["div", ["sym", "x"], ["sym", "n"]],
                ],
                ["fn", "sin", ["fn", "tan", ["sym", "x"]]],
            ] as argument,
        ] if degree in (-7, -6):
            value = build(argument, m)
            if result == signature(m.acot(value, evaluate=False)):
                return good()
            if result == signature(-m.acot(-value, evaluate=False)):
                # At x=pi, n=-pi, the polynomial derivative in
                # P_l^1(-1) is finite and its sqrt factor is zero.
                # The tangent term vanishes too, so acot(0)=pi/2.
                return bad(
                    "legendre-acot-reflection-at-zero",
                    x="pi",
                    n="-pi",
                    expected="pi/2",
                    returned="-pi/2",
                )
    if desc != ["fn", "erfi", ["fn", "acoth", ["neg", ["sym", "x"]]]]:
        return None
    x = build(["sym", "x"], m)
    if result == signature(m.erfi(m.acoth(-x, evaluate=False))):
        return good()
    reflected = m.acoth(x, evaluate=False)
    if result in (signature(m.erfi(-reflected)), signature(-m.erfi(reflected))):
        # erfi(i*a) = i*erf(a), and erf(a)>0 for real a>0.
        return bad(
            "erfi-acoth-reflection-at-zero",
            x=0,
            expected="I*erf(pi/2)",
            returned="-I*erf(pi/2)",
        )
    return None
