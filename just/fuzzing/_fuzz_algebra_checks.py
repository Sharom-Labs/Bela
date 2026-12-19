"""Independent exact checks for bounded univariate algebraic results.

No call to the operation being checked (nor to Poly, expand or a CAS gcd).
The rational-function comparison is generic, not an equality of domains.
"""

from fractions import Fraction as Q

OPS = frozenset({"apart", "together", "cancel", "trigsimp", "roots"})
ZERO, ONE, X = (Q(0),), (Q(1),), (Q(0), Q(1))


def trim(values):
    while len(values) > 1 and not values[-1]:
        values.pop()
    if len(values) > 65 or any(
        max(v.numerator.bit_length(), v.denominator.bit_length()) > 4096 for v in values
    ):
        raise ValueError("polynomial size budget")
    return tuple(values)


def add(a, b):
    out = list(a if len(a) >= len(b) else b)
    for i, v in enumerate(b if len(a) >= len(b) else a):
        out[i] += v
    return trim(out)


def mul(a, b):
    if a == ZERO or b == ZERO:
        return ZERO
    if len(a) + len(b) > 66:
        raise ValueError("polynomial degree budget")
    out = [Q(0)] * (len(a) + len(b) - 1)
    for i, u in enumerate(a):
        for j, v in enumerate(b):
            out[i + j] += u * v
    return trim(out)


def scale(a, k):
    return trim([v * k for v in a])


def expression(m, expr, x, *, trig=False):
    from just.fuzzing._fuzz_extended_checks import rational

    fuel = 160
    excluded = []

    def visit(e, depth):
        nonlocal fuel
        fuel -= 1
        if fuel < 0 or depth > 32:
            raise ValueError("expression size budget")
        if e == x and not trig:
            return X, ONE
        if e.is_Rational is True:
            return (rational(e),), ONE
        if trig and e.args == (x,):
            # Universal half-angle parametrization. Bare x is disallowed in
            # this mode: t denotes tan(x/2), not the original angle.
            s, c, d = (Q(0), Q(2)), (Q(1), Q(0), Q(-1)), (Q(1), Q(0), Q(1))
            if e.func == m.sin:
                return s, d
            if e.func == m.cos:
                return c, d
            if e.func == m.tan:
                excluded.append(c)
                return s, c
        if e.func == m.Pow and e.exp.is_Integer and abs(e.exp) <= 32:
            p, q = visit(e.base, depth + 1)
            n = int(e.exp)
            if n < 0:
                excluded.append(p)
                p, q = q, p
            if q == ZERO:
                raise ValueError("identically singular")
            a, b = ONE, ONE
            for _ in range(abs(n)):
                a, b = mul(a, p), mul(b, q)
            return a, b
        if e.func in (m.Add, m.Mul):
            a, b = (ZERO if e.func == m.Add else ONE), ONE
            for arg in e.args:
                p, q = visit(arg, depth + 1)
                a = add(mul(a, q), mul(b, p)) if e.func == m.Add else mul(a, p)
                b = mul(b, q)
            return a, b
        raise ValueError("outside exact rational expression fragment")

    p, q = visit(expr, 0)
    return p, q, excluded


def evaluate(poly, at):
    value = Q(0)
    for coefficient in reversed(poly):
        value = value * at + coefficient
    return value


def divide_linear(poly, root):
    if len(poly) == 1:
        return ZERO, poly[0]
    quotient = list(poly[1:])
    for i in range(len(quotient) - 2, -1, -1):
        quotient[i] += root * quotient[i + 1]
    return trim(quotient), poly[0] + root * quotient[0]


def divmod_poly(a, b):
    if b == ZERO:
        raise ValueError("zero polynomial divisor")
    quotient = [Q(0)] * max(1, len(a) - len(b) + 1)
    while a != ZERO and len(a) >= len(b):
        offset = len(a) - len(b)
        factor = a[-1] / b[-1]
        quotient[offset] = factor
        row = list(a)
        for i, c in enumerate(b, offset):
            row[i] -= factor * c
        a = trim(row)
    return trim(quotient), a


def pole_signature(factors):
    """Monic squarefree product: a sufficient proof of equal excluded loci."""
    poly = ONE
    for factor in factors:
        if factor == ZERO:
            raise ValueError("identically singular")
        if len(factor) > 1:
            poly = mul(poly, scale(factor, 1 / factor[-1]))
    if len(poly) == 1:
        return ONE
    a, b = poly, trim([i * c for i, c in enumerate(poly) if i])
    while b != ZERO:
        a, b = b, divmod_poly(a, b)[1]
    squarefree = divmod_poly(poly, a)[0]
    return scale(squarefree, 1 / squarefree[-1])


def check(m, op, inp, args, kw, got):
    from just.fuzzing._fuzz_extended_checks import bad, good, rational, unknown

    if not isinstance(inp, m.Expr) or len(inp.free_symbols) > 1:
        return unknown("not a univariate scalar expression")
    x = next(iter(inp.free_symbols), None)
    if x is not None and any(
        k not in {"commutative", "real"} or v is not True
        for k, v in x._assumptions_orig.items()
    ):
        return unknown("restricted symbol domain")
    if op == "roots":
        if kw or len(args) > 1 or args and args[0] != x or not isinstance(got, dict):
            return unknown("not default roots with a multiplicity dict")
        poly, denom, excluded = expression(m, inp, x)
        if len(denom) != 1 or any(len(f) != 1 for f in excluded) or poly == ZERO:
            return unknown("not a nonzero polynomial")
        degree = len(poly) - 1
        for r, count in got.items():
            root, k = rational(r), rational(count)
            if k.denominator != 1 or not 0 < k <= degree:
                return bad("root-multiplicity", root=r, returned=count, degree=degree)
            for multiplicity in range(int(k)):
                poly, remainder = divide_linear(poly, root)
                if remainder:
                    return bad(
                        "root-multiplicity",
                        root=r,
                        returned=count,
                        verified_factors=multiplicity,
                        remainder=str(remainder),
                    )
        # roots() is allowed to omit roots it can't express. A partial
        # decomposition is not a completeness refutation or certificate.
        return (
            good()
            if len(poly) == 1 and poly != ZERO
            else unknown("partial root decomposition")
        )
    if not isinstance(got, m.Expr):
        return unknown("not a scalar candidate")
    if op == "cancel" and kw.get("modulus") is not None:
        return unknown("modular cancellation")
    if not got.free_symbols <= inp.free_symbols:
        return unknown("candidate has additional symbols")
    p, q, left = expression(m, inp, x, trig=op == "trigsimp")
    r, s, right = expression(m, got, x, trig=op == "trigsimp")
    if q == ZERO or s == ZERO:
        return unknown("identically singular")
    diff = add(mul(p, s), scale(mul(r, q), -1))
    if diff == ZERO:
        if inp == got:
            return good()
        if op == "trigsimp":
            # The half-angle chart omits odd multiples of pi. With explicit
            # restrictions it does not suffice as a global domain proof.
            if left or right:
                return unknown("trigonometric domain at chart boundaries unproved")
        elif pole_signature([q, *left]) != pole_signature([s, *right]):
            return unknown("rational expression has different excluded loci")
        return good()
    # Exhibit a finite common-domain point. A degree-D nonzero polynomial
    # can exclude at most D distinct integer points.
    domain = [q, s, *left, *right]
    witness_budget = min(512, len(diff) + sum(len(f) - 1 for f in domain))
    for t in range(witness_budget):
        if evaluate(diff, t) and all(evaluate(f, t) for f in domain):
            a, b = evaluate(q, t), evaluate(s, t)
            return bad(
                "rational-function-identity",
                at=str(t),
                parameter="tan(x/2)" if op == "trigsimp" else str(x),
                expected=str(evaluate(p, t) / a),
                returned=str(evaluate(r, t) / b),
            )
    return unknown("no common-domain witness")
