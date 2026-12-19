"""Independent certificates: exact polynomial arithmetic, signs and Arb bounds."""

from fractions import Fraction
from itertools import combinations

# Captured before an isolated worker installs the SymPy dialect.
import sympy as S
from flint import arb

from .cases import polynomial_data


class Unproved(Exception):
    pass


class Wrong(Exception):
    pass


def check(valid, reason):
    if not valid:
        raise Wrong(reason)


def wire(m, value):
    if isinstance(value, (tuple, list)):
        return tuple(wire(m, a) for a in value)
    if type(value) is int:
        return S.Integer(value)
    if value is None or type(value) is bool:
        return value
    if value.is_Float:
        s, n, e, _ = map(int, value._mpf_)
        return S.Rational((-1) ** s * n) * S.Integer(2) ** e
    if value.is_Rational:
        return S.Rational(int(value.p), int(value.q))
    if value == m.I:
        return S.I
    if value == m.pi:
        return S.pi
    if value.is_Symbol:
        return S.Symbol(value.name, **value.assumptions0)
    if value.is_Add or value.is_Mul or value.is_Pow:
        return getattr(S, value.func.__name__)(*(wire(m, a) for a in value.args))
    raise Unproved(f"unsupported result: {m.srepr(value)}")


def polynomial_certificate(case, answers):
    op = case["op"]
    gens, inputs, exact_points = polynomial_data(S, case)
    if op == "solve_poly_system":
        # None is the API's alternate spelling for an inconsistent system.
        points = () if answers is None else answers
        check(len(set(points)) == len(points), "duplicate roots")
        for point in points:
            check(len(point) == len(gens), "wrong tuple arity")
            check(
                all(
                    S.Poly(p, *gens).eval(dict(zip(gens, point, strict=True))) == 0
                    for p in inputs
                ),
                f"nonzero input residual at {point}",
            )
        check(
            set(points) == exact_points,
            f"expected complete root set {sorted(exact_points)}",
        )
        return "exact substitution and complete roots from the input construction"

    # Check the two reported bases independently, without calling either
    # CAS's Groebner operation as oracle. Compare canonical basis polynomials
    # only after the exact checks, not as a substitute for them.
    order = case["order"]
    from sympy.polys.rings import ring

    r, _, _ = ring("x,y", S.QQ, order=order)
    n_expected = len(exact_points) * (2 if case["model"] == "multiple" else 1)
    canonical = []
    for basis in answers:
        values = [r.from_expr(p) for p in basis]
        check(
            values and all(p and p.LC == 1 for p in values), "basis not monic/nonzero"
        )
        for i, p in enumerate(values):
            check(p.rem(values[:i] + values[i + 1 :]) == p, "basis not reduced")
        for a, b in combinations(values, 2):
            lcm = tuple(map(max, zip(a.LM, b.LM, strict=True)))
            left = tuple(s - t for s, t in zip(lcm, a.LM, strict=True))
            right = tuple(s - t for s, t in zip(lcm, b.LM, strict=True))
            check(
                not (a.mul_monom(left) - b.mul_monom(right)).rem(values),
                "nonzero S-pair remainder",
            )
        check(
            all(not r.from_expr(p).rem(values) for p in inputs),
            "nonzero generator remainder",
        )
        # Since I is contained in the returned ideal, equal finite quotient
        # dimensions prove the opposite containment too. The construction
        # gives product degree even for repeated (nonradical) factors.
        lms = [p.LM for p in values]
        if (0, 0) in lms:
            dimension = 0
        else:
            nx = min((i for i, j in lms if j == 0), default=0)
            ny = min((j for i, j in lms if i == 0), default=0)
            check(nx > 0 and ny > 0, "returned ideal is not zero dimensional")
            dimension = sum(
                not any(i >= a and j >= b for a, b in lms)
                for i in range(nx)
                for j in range(ny)
            )
        check(
            dimension == n_expected, f"quotient dimension {dimension} != {n_expected}"
        )
        canonical.append(set(map(str, values)))
    check(canonical[0] == canonical[1], "Buchberger and F5B disagree")
    return (
        "S-pair and generator residuals, quotient dimension, Buchberger/F5B agreement"
    )


def assumptions_input(m, case):
    model, args = case["model"], case["args"]
    if case["op"] == "refine":
        x = m.Symbol("x")
        expr = {
            "sqrt": lambda: m.sqrt(x**2),
            "abs": lambda: m.Abs(x),
            "sign": lambda: m.sign(x),
            "arg": lambda: m.arg(x),
        }[model]()
        return expr, (m.Q.positive if args[0] > 0 else m.Q.negative)(x)
    if model == "power":
        x, y, n = args
        return (m.Integer(x) + m.I * y) ** n, None
    return getattr(m, model)(m.pi * m.Rational(*args)), None


def assumption_certificate(case, answer):
    op, model, args = (case[k] for k in ("op", "model", "args"))
    if op == "refine":
        sign = args[0]
        wanted = {
            "sqrt": sign * S.Symbol("x"),
            "abs": sign * S.Symbol("x"),
            "sign": sign,
            "arg": S.pi if sign < 0 else 0,
        }[model]
        if answer != wanted:
            # A counterexample can refute a formula; sample agreement cannot
            # certify it. Held expressions outside the wire format are unknown.
            for point in (sign, 2 * sign):
                x = S.Symbol("x")
                got = answer.subs(x, point)
                expected = S.sympify(wanted).subs(x, point)
                if (got - expected).is_zero is False:
                    raise Wrong(f"refinement differs at x={point}: {got} != {expected}")
            raise Unproved(
                f"refinement did not return the exact sign-domain formula {wanted}"
            )
        return (
            "principal sqrt/argument and real sign identities on the entire sign domain"
        )
    fact = case["fact"]
    if model == "power":
        x, y, n = args
        re, im = 1, 0
        for _ in range(n):
            re, im = x * re - y * im, y * re + x * im
        expected = {
            "real": im == 0,
            "zero": re == im == 0,
            "positive": im == 0 and re > 0,
            "negative": im == 0 and re < 0,
        }[fact]
    else:
        theta = Fraction(*args) % 2
        expected = (
            (0 < theta < 1)
            if model == "sin"
            else (Fraction(1, 2) < theta < Fraction(3, 2))
        )
    if answer is None:
        raise Unproved(f"unknown, exact answer is {expected}")
    check(answer is expected, f"exact expected {expected}")
    return (
        "exact Gaussian-integer multiplication"
        if model == "power"
        else "exact rational-angle quadrant"
    )


def radical_input(m, case):
    if case["op"] == "radsimp":
        a, *nums = case["nums"]
        return (
            a
            + m.Add(*(n * m.sqrt(r) for n, r in zip(nums, case["roots"], strict=True)))
        ) ** (-case["power"])
    model = case["model"]
    if model == "dyadic":
        a, b, c, d = case["nums"]
        denom = 2 ** case["digits"]
        z = m.Float(m.Rational(a * denom + b, denom), 100)
        return (
            z + m.I * m.Float(m.Rational(c * denom + d, denom), 100)
            if case["imaginary"]
            else z
        )
    if model == "tiny":
        z = m.Float(f"{case['nums'][0]}e-{case['digits']}", 130)
    else:
        z = m.Float(m.Rational(case["nums"][0], 3), 65)
    return 1 + m.I * z if case["imaginary"] else z


def arb_value(e):
    if e.is_Rational:
        return arb(int(e.p)) / arb(int(e.q))
    if e.is_Add:
        return sum(arb_value(x) for x in e.args)
    if e.is_Mul:
        result = arb(1)
        for x in e.args:
            result *= arb_value(x)
        return result
    if e.is_Pow:
        base, exp = e.args
        return arb_value(base) ** arb_value(exp)
    raise Unproved(f"cannot bound {e}")


def radical_certificate(case, answer):
    expr = wire(S, radical_input(S, case))
    if case["op"] == "radsimp":
        # Explicit multiquadratic field, exact inverse/multiplication.
        field = S.QQ.algebraic_field(*(S.sqrt(k) for k in case["roots"]))
        check(
            field.from_sympy(expr) == field.from_sympy(answer),
            "nonzero exact field residual",
        )
        return "exact equality in the generated multiquadratic field"
    if case["model"] == "dyadic":
        check(
            S.expand(expr - answer) == 0,
            "base2 rational conversion changed the encoded number",
        )
        return "exact rational equality to encoded dyadic float components"
    # The actual binary Float is serialized exactly before subtraction. Both
    # components are bounded independently, then compared in Euclidean norm.
    from flint import ctx

    residual = S.expand(expr - answer)
    re, im = residual.as_real_imag()
    digits = case["digits"] + 5 if case["model"] == "tiny" else 8
    with ctx.workdps(digits + 20):
        norm2 = arb_value(re) ** 2 + arb_value(im) ** 2
        limit2 = (arb(10) ** (-digits)) ** 2
        if norm2 > limit2:
            raise Wrong(f"certified error squared {norm2} exceeds {limit2}")
        if not norm2 <= limit2:
            raise Unproved(f"bound inconclusive: {norm2} vs {limit2}")
    return "Arb upper bound on complex absolute error"
