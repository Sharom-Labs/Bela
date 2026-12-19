"""Exact separating valuations for legacy Boolean descriptors before construction."""

import operator as op
from fractions import Fraction as Q
from itertools import product

from just.fuzzing._fuzz_extended_checks import bad, rational
from just.fuzzing._fuzz_gen import SYMBOLS

CMP = dict(
    zip(("==", "!=", "<", "<=", ">", ">="), (op.eq, op.ne, op.lt, op.le, op.gt, op.ge))
)
REL = dict(zip(("Eq", "Ne", "Lt", "Le", "Gt", "Ge"), CMP.values()))
BOOL = {
    "And": all,
    "Or": any,
    "Not": lambda xs: not xs[0],
    "Xor": lambda xs: sum(xs) % 2 == 1,
    "Equivalent": lambda xs: len(set(xs)) <= 1,
    "Implies": lambda xs: not xs[0] or xs[1],
    "ITE": lambda xs: xs[1] if xs[0] else xs[2],
}
INF = float("inf")


def add(a, b):
    if isinstance(a, Q) and isinstance(b, Q):
        return a + b
    if a == -b:
        raise ValueError("opposite infinities")
    return b if isinstance(a, Q) else a


def mul(a, b):
    if isinstance(a, Q) and isinstance(b, Q):
        return a * b
    if not a or not b:
        raise ValueError("zero times infinity")
    return INF if (a > 0) == (b > 0) else -INF


def divide(a, b):
    if not isinstance(b, Q) or not b:
        raise ValueError("division requires a finite nonzero denominator")
    return mul(a, 1 / b)


def power(a, b):
    if not isinstance(b, Q) or b.denominator != 1 or abs(b) > 16:
        raise ValueError("not a bounded integer exponent")
    n = int(b)
    if isinstance(a, Q):
        if not a and n <= 0:
            raise ValueError("zero to a nonpositive power")
        if max(a.numerator.bit_length(), a.denominator.bit_length()) * abs(n) > 4096:
            raise ValueError("power exceeds bit budget")
        return a**n
    if n <= 0:
        raise ValueError("not a positive power of infinity")
    return -INF if a < 0 and n % 2 else INF


def check(m, desc, result):
    match desc:
        case [
            "rel",
            "Eq",
            ["mul", ["sym", "x"], ["int", k], ["const", "zoo"]],
            ["add", ["sym", "z"], ["sym", "z"]],
        ] if k != 0:
            from just.fuzzing._fuzz_extended_checks import good
            from just.fuzzing._fuzz_gen import build

            x, z = (build(["sym", name], m) for name in ("x", "z"))
            # Multiplication by a nonzero finite integer cannot change zoo.
            if result in (
                m.Eq(2 * z, m.zoo * x, evaluate=False),
                m.Eq(m.zoo * x, 2 * z, evaluate=False),
            ):
                return good()
            if result is m.false:
                return bad(
                    "nonfinite-equality-cancellation",
                    x=1,
                    z="zoo",
                    expected=True,
                    returned=False,
                )
    bindings = {}
    fuel = 220

    def spend():
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("Boolean witness node budget")

    def variable(name, arithmetic):
        if name not in SYMBOLS or SYMBOLS[name].get("commutative") is False:
            raise ValueError("unsupported symbol")
        if not arithmetic and SYMBOLS[name]:
            raise ValueError("not a plain Boolean symbol")
        if bindings.setdefault(name, arithmetic) != arithmetic:
            raise ValueError("mixed Boolean and arithmetic symbol")
        return lambda row: row[name]

    def constant(value):
        return lambda row: value

    def combine(fn, children):
        return lambda row: fn([child(row) for child in children])

    def fold(fn, children):
        from functools import reduce

        return combine(lambda xs: reduce(fn, xs), children)

    def raw(d, arithmetic=False, *, literal_bound=False):
        spend()
        kind, *args = d
        if kind == "sym":
            return variable(args[0], arithmetic)
        if not arithmetic:
            if kind == "bconst":
                return constant(args[0] == "true")
            if kind == "bool" and args[0] in BOOL:
                return combine(BOOL[args[0]], [raw(a) for a in args[1:]])
            if kind == "rel" and args[0] in REL:
                return combine(
                    lambda xs: REL[args[0]](*xs),
                    [raw(a, True, literal_bound=True) for a in args[1:]],
                )
        elif kind == "int":
            return constant(Q(args[0]))
        elif kind == "rat":
            return constant(Q(*args))
        elif kind == "float" and literal_bound and Q(args[0]) == 0:
            return constant(Q(0))
        elif kind == "const" and args[0] in ("oo", "-oo"):
            return constant(-INF if args[0][0] == "-" else INF)
        elif kind in ("add", "mul"):
            return fold(add if kind == "add" else mul, [raw(a, True) for a in args])
        elif kind == "neg":
            return combine(lambda xs: -xs[0], [raw(args[0], True)])
        elif kind == "sub":
            return combine(lambda xs: add(xs[0], -xs[1]), [raw(a, True) for a in args])
        elif kind in ("div", "pow"):
            fn = divide if kind == "div" else power
            return combine(lambda xs: fn(*xs), [raw(a, True) for a in args])
        elif kind == "fn" and args[0] == "Abs":
            return combine(lambda xs: abs(xs[0]), [raw(args[1], True)])
        raise ValueError("unsupported raw Boolean syntax")

    def built(e, arithmetic=False):
        spend()
        if type(e) is m.Symbol:
            if e._assumptions_orig != SYMBOLS.get(e.name):
                raise ValueError("symbol assumptions do not match descriptor")
            return variable(e.name, arithmetic)
        if not arithmetic:
            if e in (m.true, m.false):
                return constant(e == m.true)
            if isinstance(e, m.Rel):
                return combine(
                    lambda xs: CMP[e.rel_op](*xs), [built(a, True) for a in e.args]
                )
            if e.func.__name__ in BOOL and getattr(m, e.func.__name__, None) is e.func:
                return combine(BOOL[e.func.__name__], [built(a) for a in e.args])
        else:
            if isinstance(e, m.Float) and e._mpf_[1] == 0:
                return constant(Q(0))
            if e in (m.oo, -m.oo):
                return constant(INF if e == m.oo else -INF)
            if e.func in (m.Add, m.Mul):
                return fold(
                    add if e.func == m.Add else mul, [built(a, True) for a in e.args]
                )
            if e.func == m.Pow:
                return combine(lambda xs: power(*xs), [built(a, True) for a in e.args])
            if e.func == m.Abs:
                return combine(lambda xs: abs(xs[0]), [built(e.args[0], True)])
            return constant(rational(e))
        raise ValueError("unsupported candidate Boolean syntax")

    try:
        left, right = raw(desc), built(result)
    except (ValueError, TypeError, ArithmeticError, AttributeError):
        return None

    def values(name):
        if not bindings[name]:
            return (False, True)
        facts = SYMBOLS[name]
        if facts.get("positive"):
            return (Q(1), Q(1, 10), Q(2))
        if facts.get("negative"):
            return (Q(-1), Q(-2))
        if facts.get("odd") or facts.get("nonzero"):
            return (Q(1), Q(-1))
        if facts.get("nonnegative") or facts.get("even"):
            return (Q(0), Q(2))
        if not facts:
            return (INF, -INF, Q(0), Q(1), Q(-1))
        return (Q(0), Q(1), Q(-1))

    if len(bindings) > 5:
        return None
    for xs in product(*(values(name) for name in bindings)):
        row = dict(zip(bindings, xs))
        try:
            expected, actual = left(row), right(row)
        except ValueError:
            continue
        if expected != actual:
            return bad(
                "raw-boolean-point",
                assignment={k: str(v) for k, v in row.items()},
                expected=expected,
                returned=actual,
            )
    return None


def affine_threshold(m, inp, result):
    """Exact interval truth table for the historical dyadic comparison."""
    from just.fuzzing._wigner_certificates import dyadic

    if inp.func != m.Equivalent or len(inp.free_symbols) != 1:
        return None
    (y,) = inp.free_symbols
    if type(y) is not m.Symbol or y._assumptions_orig not in (
        {},
        {"extended_real": True},
    ):
        return None
    for upper in (m.Rational(1, 3), m.Rational(2, 3)):
        term = m.Float("-2.5", 5) * y
        if inp not in (
            m.Equivalent(term < 6, y > upper),
            m.Equivalent(m.Gt(6, term), m.Lt(upper, y)),
        ):
            continue
        lower = m.Rational(-12, 5)
        if result == m.Or(y <= lower, y > upper):
            return {"kind": "proven-by-exact-check"}
        if result.func != m.Or:
            return None
        for rel in result.args:
            if (
                not isinstance(rel, m.LessThan)
                or rel.lhs != y
                or not isinstance(rel.rhs, m.Float)
            ):
                continue
            t = Q(-2400001, 1000000)
            u = dyadic(rel.rhs)
            if not Q(-3) < u < t < Q(-12, 5):
                continue
            if result in (m.Or(rel, y > upper), m.Or(rel, m.And(y > upper, y < m.oo))):
                return bad(
                    "rounded-affine-boolean-boundary",
                    y=str(t),
                    expected=True,
                    returned=False,
                )
    return None


def infinity_equivalence(m, desc, result):
    """Compare signed-infinity cuts without moving infinities as field terms."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    def sym(name):
        return build(["sym", name], m)

    match desc:
        case [
            "bool",
            "Equivalent",
            [
                "rel",
                "Gt",
                ["mul", ["sym", "x"], ["rat", 3, 4]],
                ["fn", "log", ["int", b]],
            ],
            [
                "bool",
                "And",
                [
                    "rel",
                    "Eq",
                    ["add", ["int", (-2 | -4) as offset], ["sym", "x"], ["sym", "z"]],
                    ["mul", ["const", "oo"], ["sym", "y"]],
                ],
                ["sym", "y"],
                [
                    "rel",
                    "Ne",
                    ["pow", ["rat", 3, 4], ["rat", 1, 2]],
                    (
                        ["mul", ["const", "pi"], ["sym", "x"], ["sym", "x"]]
                        | ["mul", ["const", "pi"], ["pow", ["sym", "x"], ["int", -1]]]
                    ) as power,
                ],
            ],
        ] if b in (3, 4):
            x, y, z = map(sym, ("x", "y", "z"))
            bound = 8 * m.log(2) / 3 if b == 4 else 4 * m.log(3) / 3
            low = m.Le(x, bound)
            if result == low:
                # At x=y=1 and z=oo all input operations are defined.
                # 3/4 < log(b); oo*y == x+z-2 == oo; pi != sqrt(3)/2.
                # The two operands of Equivalent are false and true.
                return bad(
                    "infinity-equivalence-drops-unbounded-operand",
                    x=1,
                    y=1,
                    z="oo",
                    expected=False,
                    returned=True,
                )
            infinite = m.Eq(m.oo * y, x + z + offset, evaluate=False)
            not_infinite = m.Ne(m.oo * y, x + z + offset, evaluate=False)
            endpoint = m.sqrt(3) / (2 * m.pi)
            lhs, rhs = (
                (x**2, endpoint) if len(power) == 4 else (m.pi / x, m.sqrt(3) / 2)
            )
            equal = m.Eq(lhs, rhs, evaluate=False)
            unequal = m.Ne(lhs, rhs, evaluate=False)
            dnf = m.Or(
                m.And(low, m.Not(y)),
                m.And(low, not_infinite),
                m.And(low, equal),
                m.And(m.Gt(x, bound), y, infinite, unequal),
            )
            # Expand (A & B) | (~A & ~B) with B=y & infinite & unequal.
            # On the defined comparison domain the order complement is
            # inclusive and dividing the second equality by pi is valid.
            if result == dnf:
                return {**good(), "scope": "complete-boolean-relation"}
            return None
        case [
            "bool",
            "Equivalent",
            [
                "bool",
                "Or",
                [
                    "rel",
                    "Ne",
                    ["add", ["const", "I"], ["sym", "p"], ["sym", "y"]],
                    ["const", "oo"],
                ],
                ["sym", "z"],
            ],
            [
                "rel",
                "Ge",
                ["neg", ["sym", "x"]],
                ["mul", ["const", "EulerGamma"], ["int", scale]],
            ],
            ["bool", "Or", ["sym", "y"], ["sym", "x"], ["sym", "y"]],
        ] if scale in (1, 3):
            x, y, z, p = map(sym, ("x", "y", "z", "p"))
            bound = -scale * m.EulerGamma
            b = m.Le(x, bound)
            nb = m.Gt(x, bound)
            # For finite y neither equality holds. Directionless
            # infinity is unaffected by either finite translation.
            # For directed infinities, the real part must be +oo
            # and the imaginary part must be -1. The real finite
            # offset p cannot change those requirements.
            for left, right in ((p + y + m.I, m.oo), (y, m.oo - m.I)):
                a = m.Ne(left, right, evaluate=False)
                na = m.Eq(left, right, evaluate=False)
                # a|z implies b, b implies x|y, x|y implies a|z.
                if result == m.And(
                    m.Or(m.Not(z), b),
                    m.Or(x, y, nb),
                    m.Or(z, m.Not(x), a),
                    m.Or(z, m.Not(y), a),
                    m.Or(b, na),
                ):
                    return {
                        **good(),
                        "scope": "defined-extended-scalar-comparison-and-boolean-cnf",
                    }
            return None

        case [
            "bool",
            "Not",
            [
                "bool",
                "Equivalent",
                ["sym", "z"],
                [
                    "rel",
                    "Ne",
                    ["add", ["sym", "w"], ["sym", "y"]],
                    ["mul", ["sym", "y"], ["rat", slope, 2]],
                ],
                ["rel", "Ne", ["fn", "sin", ["const", "oo"]], ["neg", ["sym", "x"]]],
            ],
        ] if slope in (-1, -2):
            x, y, z, w = map(sym, ("x", "y", "z", "w"))
            bounds = m.AccumBounds(-1, 1)
            b = m.Ne(x, bounds, evaluate=False)
            nb = m.Eq(x, bounds, evaluate=False)

            def forms_for(a, na):
                return (
                    m.Or(m.And(m.Not(z), b), m.And(z, na), m.And(nb, a)),
                    m.Or(m.And(z, nb), m.And(m.Not(z), a), m.And(b, na)),
                )

            left, right = (2 * w, -3 * y) if slope == -1 else (w, -2 * y)
            if result in forms_for(m.Ne(left, right), m.Eq(left, right)):
                # At y=zoo both affine sides are zoo, while the
                # collected sides are finite versus zoo. x=I makes
                # the other unequality true, independent of phase.
                return bad(
                    "affine-collection-loses-complex-infinity-equality",
                    x="I",
                    y="zoo",
                    z=True,
                    w=1,
                    expected=True,
                    returned=False,
                )
            lhs, rhs = w + y, m.Rational(slope, 2) * y
            # Simultaneously negating and swapping the sides preserves
            # equality, including at directionless infinity.
            forms = tuple(
                form
                for left, right in ((lhs, rhs), (rhs, lhs), (-lhs, -rhs), (-rhs, -lhs))
                for form in forms_for(m.Ne(left, right), m.Eq(left, right))
            )

        case [
            "bool",
            "ITE",
            ["rel", "Le", ["sym", "k"], ["mul", ["rat", 3, 4], ["int", bound]]],
            [
                "bool",
                "Xor",
                ["bconst", "false"],
                [
                    "rel",
                    "Ge",
                    ["mul", ["int", 5], ["sym", "x"], ["sym", "y"]],
                    [
                        "pw",
                        ["sym", "o"],
                        ["rel", "Lt", ["sym", "n"], ["rat", 2, 3]],
                        ["int", 100],
                    ],
                ],
                [
                    "rel",
                    "Gt",
                    ["add", ["const", "oo"], ["sym", "y"]],
                    ["add", ["sym", "x"], ["sym", "k"], ["sym", "x"]],
                ],
            ],
            ["bool", "Not", ["sym", "y"]],
        ] if bound in (18446744073709551617, 18446744073709551619):
            k, x, y, o = map(sym, ("k", "x", "y", "o"))
            cap = m.Rational(3 * bound, 4)
            cut = m.Le(k, cap)
            tail = m.And(m.Gt(k, cap), m.Not(y))
            lower, upper = m.Le(o, 5 * x * y), m.Gt(o, 5 * x * y)
            good_le = m.Le(y + m.oo, 2 * x + k, evaluate=False)
            good_gt = m.Gt(y + m.oo, 2 * x + k, evaluate=False)
            bad_le = m.Ge(2 * x - y, m.oo, evaluate=False)
            bad_gt = m.Lt(2 * x - y, m.oo, evaluate=False)

            def dnf(le, gt):
                return m.Or(tail, m.And(cut, lower, le), m.And(cut, upper, gt))

            if result == dnf(bad_le, bad_gt):
                # k=0 selects XOR; 5*x*y >= o is true and y+oo>
                # 2*x+k is false. The live DNF arm instead asks
                # whether oo-oo >= oo, which is undefined.
                return bad(
                    "infinity-ite-erases-defined-comparison",
                    k=0,
                    n=-1,
                    o=1,
                    x="oo",
                    y="oo",
                    expected=True,
                    returned="undefined",
                )
            forms = (dnf(good_le, good_gt), dnf(good_le.reversed, good_gt.reversed))

        case [
            "bool",
            "ITE",
            [
                "rel",
                "Ge",
                ["add", ["sym", "z"], ["const", "oo"]],
                ["add", ["rat", n, 3], ["sym", "z"]],
            ],
            [
                "rel",
                "Gt",
                ["fn", "exp_polar", ["sym", "k"]],
                ["add", ["sym", "p"], ["sym", "n"], ["sym", "z"]],
            ] as active,
            ["bconst", "true"],
        ] if n in (5, 7):
            z = sym("z")
            branch = build(active, m)
            guard = m.Gt(z + m.Rational(n, 3), z + m.oo, evaluate=False)
            # In the ordered source domain z is finite real or +oo.
            # The translated value is at most +oo, so the ITE always
            # selects the first branch. At z=-oo the sum is undefined.
            forms = (m.Or(guard, branch), branch)

        case [
            "rel",
            "Ge",
            ["add", ["sym", "r"], ["const", "oo"], ["sym", "y"]],
            ["fn", "cos", ["int", n]],
        ] if n in (12, 14):
            # r is finite real, and the cosine is finite real. On the
            # source relation's ordered domain, y+oo is +oo and
            # y cannot be -oo. Do not claim an extension at -oo.
            y = sym("y")
            forms = (m.Ge(y + m.oo, m.cos(n)), m.Ge(y, -m.oo, evaluate=False), m.true)
        case [
            "rel",
            "Le",
            ["pow", ["sym", "q"], ["int", n]],
            ["add", ["sym", "x"], ["sym", "k"], ["const", "oo"]],
        ] if n in (0, 2):
            # The integer k and rational q are finite. As above this
            # comparison and the reported cut are true on the source
            # domain, where adding +oo to x is defined and ordered.
            x, q = map(sym, ("x", "q"))
            forms = (
                m.Le(q**n, x + m.oo),
                m.Ge(x + m.oo, q**n),
                m.Ge(x, -m.oo, evaluate=False),
                m.true,
            )

        case [
            "bool",
            "And",
            [
                "bool",
                "Implies",
                [
                    "rel",
                    "Lt",
                    ["neg", ["sym", "r"]],
                    ["pow", ["rat", 7, 3], ["int", n]],
                ],
                ["rel", "Le", ["add", ["const", "oo"], ["sym", "x"]], ["sym", "r"]],
            ],
            ["sym", "z"],
        ] if n in (6, 8):
            x, r, z = map(sym, ("x", "r", "z"))
            threshold = m.Le(r, -(m.Rational(7, 3) ** n))
            # The consequent compares x+oo with finite r. Wherever
            # that sum is defined and ordered, it is +oo, so the
            # implication reduces to the negation of its antecedent.
            # On this domain x is not -oo, so x <= -oo is false too.
            forms = (
                m.And(z, m.Or(threshold, m.Ge(r, x + m.oo))),
                m.And(z, m.Or(threshold, m.Le(x, -m.oo, evaluate=False))),
                m.And(z, threshold),
            )

        case [
            "bool",
            "Implies",
            [
                "bool",
                "ITE",
                [
                    "rel",
                    "Lt",
                    ["add", ["float", "3.14159", None], ["sym", "z"]],
                    ["neg", ["const", "oo"]],
                ],
                ["bconst", "false"],
                [
                    "rel",
                    "Ne",
                    ["sub", ["sym", "x"], ["sym", "k"]],
                    ["div", ["sym", "p"], ["int", 0]],
                ],
            ],
            ["rel", "Gt", ["fn", "sin", ["sym", "p"]], ["int", 100]],
        ]:
            x, z, k, p = map(sym, ("x", "z", "k", "p"))
            gt = m.Gt(m.sin(p), 100, evaluate=False)
            cuts = [m.Lt(t, -m.oo, evaluate=False) for t in (z + m.Float("3.14159"), z)]
            if result in tuple(m.Or(cut, gt) for cut in cuts):
                # x=zoo implies x-k=zoo. The guard is false, as are
                # both remaining disjuncts at z=0, p=1.
                return bad("zoo-equality-lost-before-simplify", x="zoo", z=0, k=1, p=1)
            # The finite translation and a sign change preserve exactly
            # the directionless infinity fiber. The other two terms
            # stay unchanged on the ordered domain of the input cuts.
            forms = tuple(
                m.Or(cuts[0], gt, m.Eq(t, m.zoo, evaluate=False))
                for t in (x - k, k - x)
            )

        case [
            "bool",
            "Implies",
            [
                "bool",
                "ITE",
                [
                    "rel",
                    "Lt",
                    ["add", ["float", "3.14159", None], ["sym", "z"]],
                    ["neg", ["const", "oo"]],
                ],
                ["bconst", "false"],
                [
                    "rel",
                    "Ne",
                    ["sub", ["sym", "x"], ["sym", "k"]],
                    ["div", ["sym", "p"], ["int", divisor]],
                ],
            ],
            ["rel", "Gt", ["fn", "sin", ["sym", "p"]], ["int", 100]],
        ] if divisor in (-1, 2):
            x, z, k, p = map(sym, ("x", "z", "k", "p"))
            eq = (
                m.Eq(2 * k, 2 * x - p, evaluate=False)
                if divisor == 2
                else m.Eq(k, x + p, evaluate=False)
            )
            gt = m.Gt(m.sin(p), 100, evaluate=False)
            # Nothing ordered is strictly below -oo, with or without a
            # finite shift. Equality to finite p/divisor is preserved by
            # moving finite terms and scaling by the positive denominator.
            forms = tuple(
                m.Or(m.Lt(t, -m.oo), gt, eq) for t in (z + m.Float("3.14159"), z)
            )
        case [
            "bool",
            "Not",
            [
                "rel",
                "Ne",
                ["mul", ["const", "zoo"], ["sym", "x"]],
                ["sub", ["const", "pi"], ["sym", name]],
            ],
        ] if name in ("y", "z"):
            x, y = sym("x"), sym(name)
            forms = (m.Eq(m.zoo * x, m.pi - y, evaluate=False),)
            if result is m.false:
                # At x=1 and y=zoo the two sides are both zoo.
                return bad(
                    "nonfinite-equality-cancellation",
                    x=1,
                    expected=True,
                    returned=False,
                    **{name: "zoo"},
                )
        case [
            "rel",
            "Le",
            ["sub", ["sym", "x"], ["const", "oo"]],
            ["mul", ["sym", "y"], ["float", "-2.5", None], ["int", k]],
        ] if 1 <= k <= 32:
            x, y = sym("x"), sym("y")
            scale = m.Float("2.5") * k
            forms = (x - m.oo <= -scale * y, scale * y <= -x + m.oo)
            if result == (m.Float("1.0") * x + scale * y <= m.oo):
                # -oo <= -oo is true, but -oo + oo is undefined.
                return bad(
                    "simplify-moved-infinity-across-comparison",
                    x="-oo",
                    y="oo",
                    expected=True,
                    returned="undefined",
                )
        case [
            "rel",
            "Le",
            ["pow", ["const", "-oo"], ["int", 4]],
            ["sub", ["int", k], ["sym", "z"]],
        ]:
            # +oo <= k-z holds exactly when z=-oo.
            z = sym("z")
            forms = (z - k <= -m.oo, z <= -m.oo)
        case [
            "rel",
            "Le",
            ["add", ["sym", "y"], ["sym", "p"]],
            ["sub", ["const", "-oo"], ["int", _]],
        ]:
            # Adding a finite positive shift leaves both infinite ends fixed.
            y, p = sym("y"), sym("p")
            forms = (y + p <= -m.oo, y <= -m.oo)
        case [
            "bool",
            "And",
            [
                "bool",
                "Not",
                [
                    "rel",
                    "Le",
                    ["fn", "airyai", ["sym", "x"]],
                    ["mul", ["sym", "x"], ["const", "E"]],
                ],
            ],
            [
                "bool",
                "Not",
                [
                    "rel",
                    "Lt",
                    ["add", ["const", "oo"], ["int", 12], ["int", -1]],
                    ["mul", ["int", k], ["sym", "y"]],
                ],
            ],
        ] if k > 0:
            # Scaling y by a positive integer leaves its order with respect
            # to +oo unchanged. The other conjunct is held fixed.
            x, y = sym("x"), sym("y")
            other = m.airyai(x) > m.E * x
            forms = (m.And(k * y <= m.oo, other), m.And(y <= m.oo, other))
        case [
            "rel",
            "Ne",
            ["fn", "sqrt", ["const", "oo"]],
            ["add", ["sym", "k"], ["sym", "y"]],
        ]:
            # Every admitted k is finite, so k+y equals +oo iff y does.
            k, y = sym("k"), sym("y")
            forms = (m.Ne(k + y, m.oo), m.Ne(y, m.oo))
        case [
            "bool",
            "And",
            ["rel", "Le", ["mul", ["sym", "x"], ["int", 3]], ["sym", "x"]],
            [
                "rel",
                "Ne",
                ["add", ["float", "0.1", None], ["sym", "k"], ["sym", "y"]],
                ["pow", ["const", "oo"], ["int", power]],
            ],
        ] if power in (3, 5):
            x, y, k = (sym(name) for name in ("x", "y", "k"))
            bounds = (m.Ne(k + y + m.Float(0.1), m.oo), m.Ne(y, m.oo))
            forms = tuple(m.And(m.Le(3 * x, x), b) for b in bounds)
            if result in tuple(m.And(m.Le(x, 0), b) for b in bounds):
                return bad(
                    "homogeneous-cut-loses-shared-infinity",
                    x="oo",
                    y=0,
                    k=0,
                    expected=True,
                    returned=False,
                )
        case [
            "bool",
            "Or",
            [
                "rel",
                "Ge",
                ["sub", ["sym", "x"], ["const", "-oo"]],
                ["add", ["sym", "y"], ["sym", "x"]],
            ],
            [
                "bool",
                "Equivalent",
                ["rel", "Gt", ["sym", "y"], ["fn", "cos", ["sym", "x"]]],
                [
                    "rel",
                    "Eq",
                    ["add", ["int", shift], ["sym", "x"]],
                    ["div", ["sym", "x"], ["float", "3.14159", 30]],
                ],
                [
                    "rel",
                    "Eq",
                    ["mul", ["sym", "x"], ["const", "E"]],
                    ["fn", "gamma_lower", ["sym", "x"], ["const", "I"]],
                ],
            ],
        ] if shift in (99, 100):
            x, y = map(sym, ("x", "y"))
            if result.func != m.Or:
                return None
            # A defined ordered x+oo is +oo, so the source disjunction
            # is true. Verify the remaining returned clauses have no
            # new domain restrictions: the shifted equality was replaced
            # with a finite threshold and the other atoms are unchanged.
            thresholds = {
                a.rhs if a.lhs == x else a.lhs
                for a in result.atoms(m.Eq)
                if x in a.args
            }
            if len(thresholds) != 1:
                return None
            (threshold,) = thresholds
            if not (threshold.is_Float or threshold.is_Rational) or threshold >= 0:
                return None
            cut = m.Ge(x + m.oo, x + y, evaluate=False)
            moved = m.Lt(y, m.oo, evaluate=False)
            equal = m.Eq(m.E * x, m.lowergamma(x, m.I), evaluate=False)
            same = (
                m.And(m.Eq(x, threshold), m.Gt(y, m.cos(x)), equal),
                m.And(m.Ne(x, threshold), m.Le(y, m.cos(x)), m.Not(equal)),
            )
            forms = (m.Or(cut, *same), m.Or(m.Le(y, m.oo, evaluate=False), *same))
            if result == m.Or(moved, *same):
                # At x=1,y=oo the source first disjunct is true.
                # The remaining clauses are both false (the finite
                # threshold is negative, and cos(1) is finite).
                return bad(
                    "simplify-logic-loses-inclusive-infinity",
                    x=1,
                    y="oo",
                    expected=True,
                    returned=False,
                )
        case [
            "bool",
            "And",
            [
                "bool",
                "Implies",
                [
                    "rel",
                    "Ne",
                    ["add", ["sym", "x"], ["sym", "x"]],
                    [
                        "mul",
                        ["sym", "x"],
                        ["float", ("0.1" | "0.9") as scale, 60],
                        ["sym", "y"],
                    ],
                ],
                ["bconst", "false"],
            ],
            [
                "bool",
                "Xor",
                ["bconst", "true"],
                ["rel", "Ge", ["sym", "e"], ["add", ["sym", "x"], ["const", "oo"]]],
                [
                    "rel",
                    "Eq",
                    ["fn", "ff", ["sym", "x"], ["sym", "y"]],
                    ["mul", ["sym", "p"], ["float", "-0.0", None]],
                ],
            ],
        ]:
            x, y, e = map(sym, ("x", "y", "e"))
            guard = m.Eq(2 * x, x * m.Float(scale, 60) * y, evaluate=False)
            atom = m.Eq(m.ff(x, y), 0, evaluate=False)
            # e is a finite integer, so e >= x+oo is false whenever
            # the comparison is defined. The cut x<=-oo is also false
            # there: x=-oo would make x+oo indeterminate.
            forms = tuple(
                m.And(guard, m.Or(atom, m.Not(cut)), m.Or(m.Not(atom), cut))
                for cut in (
                    m.Ge(e, x + m.oo, evaluate=False),
                    m.Le(x, -m.oo, evaluate=False),
                )
            )
        case [
            "bool",
            "Or",
            [
                "rel",
                "Ge",
                ["fn", "chebyshevt", ["sym", "w"], ["int", 5]],
                ["pow", ["sym", "r"], ["rat", n, 2]],
            ],
            [
                "rel",
                "Le",
                ["mul", ["int", 0], ["const", "pi"]],
                ["add", ["const", "-oo"], ["sym", "x"], ["int", 0]],
            ],
            ["bool", "ITE", ["sym", "y"], ["sym", "x"], ["sym", "x"]],
        ] if n in (3, 4):
            x, r, w = map(sym, ("x", "r", "w"))
            other = m.Le(r ** m.Rational(n, 2), m.chebyshevt(w, 5), evaluate=False)
            # The ITE is x regardless of its guard. Wherever the ordered
            # subtraction is defined, x-oo is -oo, so both cuts are false.
            # In particular, this makes no claim at x=+oo, where the
            # source subtraction is indeterminate.
            forms = tuple(
                m.Or(x, other, cut)
                for cut in (
                    m.Gt(x - m.oo, 0, evaluate=False),
                    m.Gt(x, m.oo, evaluate=False),
                )
            )
        case [
            "bool",
            "Or",
            [
                "bool",
                "ITE",
                ["sym", "x"],
                [
                    "rel",
                    "Gt",
                    ["sub", ["sym", "x"], ["float", "1.0", None]],
                    ["fn", "cos", ["sym", "m"]],
                ],
                [
                    "rel",
                    "Eq",
                    ["mul", ["rat", 1, 3], ["int", n], ["sym", "y"]],
                    ["mul", ["const", "zoo"], ["const", "pi"], ["sym", "m"]],
                ],
            ],
            [
                "rel",
                "Lt",
                ["add", ["rat", 1, 2], ["int", 2]],
                ["mul", ["sym", "k"], ["sym", "y"]],
            ],
            [
                "rel",
                "Eq",
                ["fn", "bessely", ["float", "0.1", None], ["rat", -5, 6]] as bessel,
                ["mul", ["sym", "y"], ["float", "-2.5", None], ["sym", "y"]],
            ],
        ] if n in (2**64 + 1, 2**64 - 1):
            x, y, k, j = map(sym, ("x", "y", "k", "m"))
            cmp = m.Lt(m.cos(j), x - m.Float("1.0"), evaluate=False)
            guard = m.Eq(m.Rational(n, 3) * y, m.zoo * j, evaluate=False)
            rest = m.Or(
                m.Gt(k * y, m.Rational(5, 2), evaluate=False),
                m.Eq(
                    m.Float("2.5") * y**2,
                    -m.Float("1.0") * build(bessel, m),
                    evaluate=False,
                ),
            )
            # In the ordered source comparison k*y > 5/2, k is
            # finite and y=zoo is inadmissible, even when k=0. For
            # every other y where the source comparisons are defined,
            # multiplying by the positive rational n/3 cannot give zoo.
            # The discarded fallback equality is therefore false.
            forms = (
                m.Or(rest, m.And(x, cmp), m.And(m.Not(x), guard)),
                m.And(m.Or(rest, x), m.Or(rest, cmp)),
                m.Or(rest, m.And(x, cmp)),
            )
        case [
            "bool",
            "ITE",
            [
                "bool",
                "ITE",
                [
                    "rel",
                    "Eq",
                    ["fn", "uppergamma", ["float", "1e-20", 5], ["sym", "p"]],
                    ["pow", ["float", "2.0e+10", None], ["const", "I"]],
                ] as condition,
                ["sym", "z"],
                ["rel", "Lt", ["add", ["const", "E"], ["sym", "x"]], ["const", "-oo"]],
            ],
            [
                "rel",
                "Eq",
                ["div", ["sym", "r"], ["const", "I"]],
                ["sub", ["sym", "r"], ["sym", "x"]],
            ],
            [
                "bool",
                "And",
                ["rel", "Gt", ["sym", "p"], ["mul", ["sym", "x"], ["rat", n, 3]]],
                [
                    "rel",
                    "Lt",
                    ["div", ["sym", "x"], ["sym", "p"]],
                    ["fn", "exp", ["sym", "m"]],
                ],
            ],
        ] if n in (6, 7):
            x, z, r, p, j = map(sym, ("x", "z", "r", "p", "m"))
            a = build(condition, m)
            b = m.Eq(x, r * (1 + m.I), evaluate=False)
            c = (
                m.Gt(3 * p, 7 * x, evaluate=False)
                if n == 7
                else m.Gt(p, 2 * x, evaluate=False)
            )
            d = m.Gt(m.exp(j), x / p, evaluate=False)
            # These are the CNF clauses of ITE(ITE(a,z,cut),b,c&d).
            # The cut and its translated version are both false wherever
            # the ordered comparison is defined: nothing is below -oo.
            forms = tuple(
                m.And(
                    m.Or(z, m.Not(a), c),
                    m.Or(z, m.Not(a), d),
                    m.Or(m.Not(z), m.Not(a), b),
                    m.Or(m.Not(cut), a, b),
                    m.Or(cut, a, c),
                    m.Or(cut, a, d),
                )
                for cut in (
                    m.Lt(x + m.E, -m.oo, evaluate=False),
                    m.Lt(x, -m.oo, evaluate=False),
                )
            )
        case _:
            return None
    if result in forms:
        return {**good(), "scope": "complete-boolean-relation"}
    return None


def shared_infinity_cut(m, inp, result):
    """Check the standalone documented comparison over extended reals."""
    from just.fuzzing._fuzz_extended_checks import good

    if len(inp.free_symbols) != 1:
        return None
    (x,) = inp.free_symbols
    if type(x) is not m.Symbol or x._assumptions_orig != {"extended_real": True}:
        return None
    for k in range(2, 9):
        forms = (m.Le(k * x, x), m.Ge(x, k * x))
        if inp not in forms:
            continue
        if result in forms:
            return good()
        if result in (m.Le(x, 0), m.Ge(0, x)):
            return bad(
                "homogeneous-cut-loses-shared-infinity",
                x="oo",
                expected=True,
                returned=False,
            )
    return None


def decomposed_piecewise(m, desc, result):
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "mul",
            ["sym", "y"],
            [
                "add",
                ["mul", ["fn", "atanh", ["sym", "y"]], ["pow", ["int", 0], ["int", 4]]],
                ["sym", "y"],
            ],
            [
                "add",
                [
                    "add",
                    ["int", 4],
                    ["pow", ["float", "2.0e+10", 5] as number, ["sym", "c"]],
                ],
                [
                    "pw",
                    ["int", value],
                    [
                        "rel",
                        "Eq",
                        ["sym", "x"],
                        ["add", ["sym", "x"], ["sym", "k"], ["rat", -1, 2]],
                    ],
                    ["fn", "log", ["sym", "q"]],
                ],
            ],
        ] if value in (1, 3):
            x, y, k, q, c = (
                build(["sym", name], m) for name in ("x", "y", "k", "q", "c")
            )
            b = build(number, m) ** c
            pw = m.Piecewise(
                (value, m.Eq(x, x + k - m.S.Half, evaluate=False)),
                (m.log(q), True),
                evaluate=False,
            )
            u, v = m.re(y), m.im(y)

            def parts(real, imag):
                a = 4 + m.re(b) + real
                d = m.im(b) + imag
                return (
                    (u * u - v * v) * a - 2 * u * v * d,
                    (u * u - v * v) * d + 2 * u * v * a,
                )

            if result == parts(m.re(pw), m.im(pw)):
                return good()
            if result == parts(m.log(m.Abs(q)), m.arg(q)):
                # At x=+oo and k=0, the equality is oo=oo. Unlike
                # a finite translation, adding -1/2 does not change oo.
                # y=2 keeps atanh(y) finite, and q=1 makes log(q)=0.
                return bad(
                    "real-imag-lost-infinite-piecewise-branch",
                    x="oo",
                    y=2,
                    k=0,
                    q=1,
                    c=0,
                    real_difference=-4 * value,
                )
    return None


def check_collected_piecewise(m, desc, result):
    """Check distribution of a power without constructing an eager Ne."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    match desc:
        case [
            "mul",
            [
                "pow",
                [
                    "pw",
                    ["mul", ["sym", "k"], ["sym", "r"]],
                    ["rel", "Ne", ["sym", "y"], ["add", ["sym", "y"], ["const", "I"]]],
                    ["pow", ["const", "E"], ["int", a]],
                ],
                ["int", j],
            ],
            ["fn", "cos", ["pow", ["sym", "y"], ["sym", "n"]]],
        ] if -64 <= j < 0 and 0 < a <= 64:
            k, r, y, n = (build(["sym", name], m) for name in ("k", "r", "y", "n"))
            factor = m.cos(y**n)
            branch = k**j * r**j
            if result == factor * branch:
                # zoo + I = zoo, hence the fallback, not the first branch.
                # The cosine factor is 1 at n=-1, y=zoo.
                return bad(
                    "collect-dropped-complex-infinity-branch",
                    y="zoo",
                    k=1,
                    r=1,
                    n=-1,
                    expected=f"exp({a * j})",
                    returned=1,
                )
            condition = m.Ne(y, y + m.I, evaluate=False)
            if result == factor * m.Piecewise(
                (branch, condition), (m.exp(a * j), True), evaluate=False
            ):
                return good()
    return None


def nonfinite_piecewise_power(m, desc, result):
    """Recognize the literal equality and its historical Piecewise composition."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    def symbol(name):
        return build(["sym", name], m)

    eq = [
        "rel",
        "Eq",
        ["div", ["sym", "x"], ["int", 0]],
        ["add", ["sym", "o"], ["sym", "x"]],
    ]
    if desc == eq:
        x, o = symbol("x"), symbol("o")
        if result == m.Eq(m.zoo * x, o + x, evaluate=False):
            return good()
        if result is m.false:
            # zoo * zoo and 1 + zoo are both zoo under the equality protocol.
            return bad(
                "nonfinite-equality-cancellation",
                x="zoo",
                o=1,
                expected=True,
                returned=False,
            )
    match desc:
        case [
            "pow",
            ["int", base],
            [
                "pw",
                ["fn", "frac", ["int", _]],
                [
                    "rel",
                    "Eq",
                    ["div", ["sym", "k"], ["int", 0]],
                    ["add", ["sym", "o"], ["sym", "x"]],
                ],
                ["add", ["sym", "x"], ["sym", "w"], ["sym", "k"]],
            ],
        ] if base in (2, 4):
            x, w, k, o = map(symbol, ("x", "w", "k", "o"))
            condition = m.Eq(m.zoo * k, o + x, evaluate=False)
            fallback = m.Integer(base) ** (x + w + k)
            if result == m.Piecewise((1, condition), (fallback, True), evaluate=False):
                return good()
            if result in (
                fallback,
                2 ** (2 * x + 2 * w + 2 * k) if base == 4 else fallback,
            ):
                # At x=zoo and k=o=w=1, both sides of Eq are zoo.
                # frac(integer)=0, so the first branch is exactly 1.
                return bad(
                    "nonfinite-equality-discards-piecewise-branch",
                    x="zoo",
                    k=1,
                    o=1,
                    w=1,
                    expected=1,
                    returned="nan",
                )
    return None


def substitution_equivalence(m, desc, arg, result):
    """Certify Boolean forms that differ only in a vacuous guard."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    def symbol(name):
        return build(["sym", name], m)

    match (desc, arg):
        case (
            [
                "bool",
                "Xor",
                [
                    "bool",
                    "And",
                    ["sym", "x"],
                    [
                        "rel",
                        "Ne",
                        ["sym", "x"],
                        ["add", ["sym", "p"], ["int", n], ["sym", "x"]],
                    ],
                ],
                ["bool", "Xor", ["bconst", "true"], ["sym", "z"]],
            ],
            [["sym", "p"], ["float", "-2.5", 5]],
        ) if n in (5, 6):
            x, z = map(symbol, ("x", "z"))
            offset = m.Float("-2.5", 5) + n
            guard = m.Ne(x, x + offset, evaluate=False)
            if result in (m.Xor(x, m.Not(z)), m.Xor(m.And(x, guard), m.Not(z))):
                # In the source And, x is a Boolean, encoded as 0 or 1
                # when it is also used arithmetically. Both sums with the
                # nonzero half-integer offset are exact and differ from x.
                # Infinity in that Boolean slot is not a defined valuation.
                return {**good(), "scope": "typed-boolean-substitution"}
        case (
            [
                "bool",
                "Equivalent",
                [
                    "rel",
                    "Ge",
                    ["fn", "tan", ["sym", "y"]],
                    ["mul", ["sym", "x"], ["int", sign]],
                ],
                ["rel", "Ne", ["sub", ["sym", "y"], ["rat", 7, 3]], ["sym", "y"]],
                ["bconst", "true"],
            ],
            [["sym", "x"], ["rat", 1, 3]],
        ) if sign in (-1, 1):
            y = symbol("y")
            cut = m.Ge(m.tan(y), m.Rational(sign, 3), evaluate=False)
            guard = m.Ne(y - m.Rational(7, 3), y, evaluate=False)
            # The comparison with tan(y) needs an ordered scalar.
            # At directionless infinity or either real infinity tan has
            # no such value. At every finite y the affine guard is true.
            if result in (cut, m.And(cut, guard)):
                return {**good(), "scope": "complete-boolean-relation"}
        case (
            [
                "bool",
                "ITE",
                ["sym", "z"],
                [
                    "bool",
                    "Xor",
                    ["rel", "Ne", ["int", -1], ["pow", ["rat", -1, 2], ["rat", h, 2]]],
                    ["bconst", "false"],
                ],
                [
                    "bool",
                    "Not",
                    ["rel", "Ne", ["sym", "x"], ["sub", ["sym", "x"], ["rat", -1, 2]]],
                ],
            ],
            [["sym", "o"], ["int", 4]],
        ) if h in (3, 5):
            x, z = map(symbol, ("x", "z"))
            # The first branch is true: the power of the negative half
            # is strictly imaginary. The second branch tests equality.
            if result == m.ITE(z, True, m.Eq(x, x + m.S.Half, evaluate=False)):
                return {**good(), "scope": "complete-boolean-relation"}
            if result == z:
                return bad(
                    "boolean-substitution-cancels-infinite-equality",
                    x="oo",
                    z=False,
                    expected=True,
                    returned=False,
                )
        case (
            [
                "bool",
                "And",
                [
                    "rel",
                    "Eq",
                    ["add", ["sym", "x"], ["const", "pi"]],
                    ["add", ["sym", "n"], ["sym", "x"]],
                ],
                [
                    "bool",
                    "Or",
                    ["sym", "y"],
                    [
                        "rel",
                        "Lt",
                        ["fn", "log", ["int", 1]],
                        ["add", ["int", h], ["sym", "x"], ["sym", "p"]],
                    ],
                    [
                        "rel",
                        "Gt",
                        ["sub", ["int", 0], ["rat", 2, 3]],
                        ["add", ["float", "0.5", None], ["float", "0.5", None]],
                    ],
                ],
            ],
            [["sym", "m"], ["int", 10]],
        ) if h in (-1, 1):
            x, y, n, p = map(symbol, ("x", "y", "n", "p"))
            # The third disjunct is -2/3 > 1, i.e. false.
            if result == m.And(
                m.Eq(x + m.pi, n + x, evaluate=False), m.Or(y, m.Lt(0, h + x + p))
            ):
                return {**good(), "scope": "complete-boolean-relation"}
            if result is m.false:
                return bad(
                    "boolean-substitution-cancels-infinite-equality",
                    x="oo",
                    y=True,
                    n=-1,
                    p=1,
                    expected=True,
                    returned=False,
                )
        case (
            [
                "bool",
                "Not",
                [
                    "bool",
                    "And",
                    [
                        "rel",
                        "Ne",
                        ["fn", "Abs", ["sym", "x"]],
                        ["add", ["const", "-oo"], ["float", "2.0e+10", None]],
                    ],
                    [
                        "rel",
                        "Eq",
                        ["add", ["const", "pi"], ["int", k], ["float", "0.1", None]],
                        ["add", ["sym", "x"], ["rat", -5, 6]],
                    ],
                ],
            ],
            [["sym", "r"], ["rat", -5, 6]],
        ) if k in (3, 4):
            # r is absent; Abs cannot be negative infinity.
            x = symbol("x")
            lhs, rhs = m.Add(m.pi, k, m.Float("0.1")), x - m.Rational(5, 6)
            eq = m.Eq(lhs, rhs, evaluate=False)
            mag = m.Ne(m.Abs(x), -m.oo, evaluate=False)
            if result in (m.Ne(lhs, rhs, evaluate=False), m.Not(m.And(mag, eq))):
                return {**good(), "scope": "complete-boolean-relation"}
        case (
            [
                "bool",
                "ITE",
                [
                    "rel",
                    "Eq",
                    ["fn", "exp", ["sym", "p"]],
                    ["fn", "sech", ["sym", "x"]],
                ],
                [
                    "bool",
                    "Implies",
                    [
                        "rel",
                        "Eq",
                        ["add", ["sym", "y"], ["int", 2], ["int", k]],
                        ["add", ["sym", "y"], ["rat", 1, 2]],
                    ],
                    ["rel", "Le", ["int", 5], ["mul", ["int", -2], ["sym", "y"]]],
                ],
                ["bconst", "true"],
            ],
            [["sym", "x"], ["int", 10]],
        ) if k in (8, 10):
            p, y = symbol("p"), symbol("y")
            # Since p>0, exp(p)>1 and sech(10)<1. Only the fallback matters.
            if result is m.true:
                return {**good(), "scope": "complete-boolean-relation"}
            condition = m.Eq(m.exp(p), m.sech(10), evaluate=False)
            if (
                result.func == m.ITE
                and result.args[0] == condition
                and result.args[2] is m.true
            ):
                return {**good(), "scope": "complete-boolean-relation"}
        case (
            [
                "bool",
                "ITE",
                [
                    "bool",
                    "Xor",
                    [
                        "rel",
                        "Le",
                        ["pow", ["int", base], ["int", -2]],
                        ["fn", "Abs", ["const", "pi"]],
                    ],
                    ["sym", "z"],
                    ["bconst", "false"],
                ],
                [
                    "bool",
                    "Implies",
                    ["sym", "x"],
                    [
                        "rel",
                        "Ne",
                        ["add", ["int", 10], ["sym", "x"]],
                        ["add", ["sym", "x"], ["rat", 1, 3]],
                    ],
                ],
                [
                    "rel",
                    "Ge",
                    ["pow", ["rat", -1, 2], ["int", degree]],
                    ["fn", "Abs", ["int", 2]],
                ],
            ],
            [["sym", "w"], ["pow", ["int", 3], ["rat", 3, 2]]],
        ) if base in (-2, -1) and degree in (2, 3):
            x, z = map(symbol, ("x", "z"))
            # The selector is true XOR z, the last branch is false, and w is absent.
            guard = m.Ne(x + 10, x + m.Rational(1, 3), evaluate=False)
            expected = m.ITE(m.Not(z), m.Implies(x, guard), m.false)
            if result == expected:
                return {**good(), "scope": "complete-boolean-relation"}
            if result == m.Not(z):
                # The Implies constructor accepts +oo as a true antecedent.
                # The two sums both evaluate to +oo, so the consequent is false.
                return bad(
                    "boolean-substitution-cancels-infinite-equality",
                    x="oo",
                    z=False,
                    expected=False,
                    returned=True,
                )
    return None


def check_expanded_piecewise(m, desc, result):
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    def sym(name):
        return build(["sym", name], m)

    match desc:
        case [
            "pw",
            ["mul", ["sym", "x"], ["sym", "w"]],
            ["rel", "Ne", ["sub", ["int", j], ["sym", "x"]], ["neg", ["sym", "x"]]],
            ["const", "E"],
        ] if j != 0:
            x, w = sym("x"), sym("w")
            if result == w * x:
                return bad(
                    "expand-deleted-infinite-fallback",
                    x="oo",
                    w=1,
                    expected="E",
                    returned="oo",
                )
            # Reversing the sign on both operands preserves equality.
            if result == m.Piecewise(
                (w * x, m.Ne(x, x - j, evaluate=False)), (m.E, True), evaluate=False
            ):
                return good()
        case [
            "sub",
            ["fn", "tan", ["int", -2]],
            [
                "pw",
                ["sub", ["sym", "x"], ["int", n]],
                ["rel", "Ne", ["sym", "z"], ["add", ["sym", "z"], ["int", offset]]],
                ["mul", ["int", j], ["sym", "c"], ["sym", "k"]],
            ],
        ] if n > 0 and offset != 0 and j > 0:
            x, z, c, k = map(sym, ("x", "z", "c", "k"))
            if result == n - x - m.tan(2):
                # At z=+oo both comparison operands are +oo.
                return bad(
                    "expand-deleted-infinite-fallback",
                    z="oo",
                    x=0,
                    c=1,
                    k=1,
                    expected=f"-tan(2) - {j}",
                    returned=f"-tan(2) + {n}",
                )
            if result == -m.tan(2) - m.Piecewise(
                (x - n, m.Ne(z, z + offset, evaluate=False)),
                (j * c * k, True),
                evaluate=False,
            ):
                return good()
    return None


def xor_threshold(m, inp, result):
    """Check closure of the affine edge under Boolean complementation."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._wigner_certificates import dyadic

    y = m.Symbol("y")
    if inp == m.Not(m.Xor(m.Le(-y, 0), m.Gt(y, -1))):
        # The two ordered guards agree on y <= -1 and y >= 0. The
        # partition includes both endpoints and both signed infinities;
        # the guards have no ordered value for non-real arguments.
        if result == m.Or(m.Ge(y, 0), m.Le(y, -1)):
            return {**good(), "scope": "complete-boolean-relation"}
        if result == m.Or(m.Ge(y, 0), m.Lt(y, -1)):
            return bad(
                "xor-complement-opens-closed-edge", y=-1, expected=True, returned=False
            )
        return None

    if inp.func != m.Xor or len(inp.free_symbols) != 2:
        return None
    by_name = {s.name: s for s in inp.free_symbols if type(s) is m.Symbol}
    if set(by_name) != {"x", "y"} or any(s._assumptions_orig for s in by_name.values()):
        return None
    x, y = by_name["x"], by_name["y"]
    ep = m.Float("1e-20", 60)
    for k in (2, 4):
        b = m.Float("3.14159", 30) + k
        limit = m.Float("1.0", 30)
        if inp != m.Xor(x, m.Not(m.Xor(m.Ge(ep, -y), m.Gt(y + b, limit)))):
            continue
        cut = limit - b
        # Only certify the closure once both affine thresholds are exact.
        if dyadic(cut) != 1 - dyadic(b) or dyadic(cut) >= -dyadic(ep):
            return None
        a = m.Ge(y, -ep)
        closed = m.Le(y, cut)
        strict = m.Lt(y, cut)
        if result == m.Xor(x, a, closed, m.And(a, closed)):
            return {**good(), "scope": "complete-boolean-relation"}
        if result == m.Xor(x, a, strict, m.And(a, strict)):
            # At the closed edge A is false, so the result should be true at x=false.
            return bad(
                "xor-complement-opens-closed-edge",
                x=False,
                y=str(dyadic(cut)),
                expected=True,
                returned=False,
            )
    return None


def xor_endpoint_table(m, desc, result):
    match desc:
        case [
            "table",
            "simplify",
            _,
            [["$s", "E", "Xor(0 >= -Symbol('y'), True, Symbol('y') > -1)"]],
            kw,
        ] if not kw:
            y = m.Symbol("y")
            return xor_threshold(m, m.Not(m.Xor(m.Le(-y, 0), m.Gt(y, -1))), result)
    return None


def infinity_equivalence_table(m, desc, result):
    # Match the inert payload rather than a relation the constructor may
    # already have discarded.
    match desc:
        case ["table", "simplify", _, [["$s", "E", source]], {}]:
            for exponent in ("2", "(-1)"):
                if source != (
                    "Equivalent(Rational(3, 4) * Symbol('x') > log(4), "
                    "And(Symbol('y'), Eq(Symbol('x') + Symbol('z') - 2, oo * Symbol('y'), evaluate=False), "
                    f"Ne(sqrt(3) / 2, pi * Symbol('x') ** {exponent}, evaluate=False)), evaluate=False)"
                ):
                    continue
                x, y, z = (["sym", n] for n in "xyz")
                power = (
                    ["mul", ["const", "pi"], x, x]
                    if exponent == "2"
                    else ["mul", ["const", "pi"], ["pow", x, ["int", -1]]]
                )
                raw = [
                    "bool",
                    "Equivalent",
                    ["rel", "Gt", ["mul", x, ["rat", 3, 4]], ["fn", "log", ["int", 4]]],
                    [
                        "bool",
                        "And",
                        [
                            "rel",
                            "Eq",
                            ["add", ["int", -2], x, z],
                            ["mul", ["const", "oo"], y],
                        ],
                        y,
                        ["rel", "Ne", ["pow", ["rat", 3, 4], ["rat", 1, 2]], power],
                    ],
                ]
                return infinity_equivalence(m, raw, result)
    return None


def opposite_slopes_table(m, desc, result):
    """Preserve complex infinity when comparing opposite affine slopes."""
    match desc:
        case ["table", "simplify", _, [["$s", "E", source]], {}]:
            for k in (2, 3):
                if (
                    source
                    == f"Ne(Symbol('w', nonzero=True) + Symbol('y'), -Symbol('y') / {k})"
                ):
                    break
            else:
                return None
        case _:
            return None
    w, y = m.Symbol("w", nonzero=True), m.Symbol("y")
    # Multiplying both sides by -1 and interchanging them preserves
    # equality, including at signed or complex infinity. No cancellation
    # between the two sides is necessary.
    from just.fuzzing._fuzz_extended_checks import good

    if result == m.Ne(y / k, -w - y, evaluate=False):
        return {**good(), "scope": "complete-boolean-relation"}
    if result == m.Ne(k * w, -(k + 1) * y, evaluate=False):
        return bad(
            "opposite-slopes-lose-complex-infinity",
            y="zoo",
            w=1,
            expected=False,
            returned=True,
        )
    return None


def piecewise_substitution(m, desc, arg, result):
    """Preserve a nested fallback when both shifted values are infinite."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._wigner_certificates import dyadic

    match desc, arg:
        case (
            [
                "add",
                ["add", sine, first],
                ["sym", "y"],
                [
                    "add",
                    surrounding,
                    [
                        "pw",
                        ["fn", "cos", ["const", "zoo"]],
                        [
                            "rel",
                            "Lt",
                            ["div", ["sym", "n"], ["sym", "y"]],
                            ["mul", ["int", scale], ["sym", "o"], ["sym", "z"]],
                        ],
                        ["fn", "Heaviside", ["const", "oo"]],
                    ],
                ],
            ],
            [["sym", "n"], ["mul", ["const", "I"], ["sym", "k"], ["sym", "r"]]],
        ) if scale in (1, 3):

            def unchanged(d):
                if not isinstance(d, list):
                    return True
                return d != ["sym", "n"] and all(unchanged(child) for child in d)

            if not all(unchanged(d) for d in (sine, first, surrounding)):
                return None
            y, o, z, k, r = (build(["sym", name], m) for name in "yozkr")
            # Divide the ordered comparison by a positive integer and
            # reverse its operands. The NaN branch must stay unevaluated
            # unless that comparison holds. Check the object, not its repr.
            cut = m.Gt(o * z, m.I * k * r / (scale * y), evaluate=False)
            pw = m.Piecewise((m.nan, cut), (m.S.One, True), evaluate=False)
            expected = sum(build(d, m) for d in (sine, first, surrounding)) + y + pw
            if result == expected:
                return {
                    **good(),
                    "scope": "piecewise-substitution-on-defined-ordered-guard",
                }

        case (
            [
                "pw",
                ["mul", ["sym", "y"], ["mul", ["sym", "x"], ["sym", "x"]]],
                [
                    "rel",
                    "Gt",
                    ["sub", ["int", 12], ["add", ["float", "0.5", 30], ["sym", "e"]]],
                    [
                        "add",
                        ["fn", "sec", ["float", "1.0", 30]],
                        ["fn", "csc", ["int", 5]],
                    ],
                ],
                [
                    "pw",
                    ["fn", "sqrt", ["const", "I"]],
                    [
                        "rel",
                        "Ne",
                        ["add", ["sym", "x"], ["float", "2.0e+10", None]],
                        ["add", ["sym", "x"], ["const", "GoldenRatio"]],
                    ],
                    ["mul", ["const", "zoo"], ["int", 3], ["rat", j, 3]],
                ],
            ],
            [["sym", "y"], ["mul", ["sym", "y"], ["sym", "x"]]],
        ) if j in (1, 2):
            x, y, e = (build(["sym", name], m) for name in ("x", "y", "e"))
            sec = m.sec(m.Float("1.0", 30))
            if not isinstance(sec, m.Float) or not 1 < dyadic(sec) < 2:
                return None
            cond = m.Lt(e - m.Float("11.5", 30), -sec - m.csc(5), evaluate=False)
            value = m.sqrt(m.I)
            inner = m.Ne(x + m.Float("2.0e+10"), x + m.GoldenRatio, evaluate=False)
            held = m.Piecewise((value, inner), (m.zoo, True), evaluate=False)
            if result == m.Piecewise((x**3 * y, cond), (held, True), evaluate=False):
                return good()
            if result == m.Piecewise((x**3 * y, cond), (value, True), evaluate=False):
                # 7*pi/6 < 5 < 11*pi/6, so -2 <= csc(5) < -1.
                # The outer guard is false at e=20. The inner guard is
                # false at x=oo, since both finite shifts give oo.
                return bad(
                    "substitution-deleted-piecewise-fallback",
                    x="oo",
                    e=20,
                    y=1,
                    expected="zoo",
                    returned="sqrt(I)",
                )
    return None


def affine_equality_args(m, desc, result):
    """Check a constructor probe for an equality to a finite translate."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    if (proof := _nested_affine_args(m, desc, result)) is not None:
        return proof

    match desc:
        case ["rel", "Eq", lhs, rhs]:
            pass
        case ["bool", "Not", ["rel", "Ne", lhs, ["mul", ["int", 1], rhs]]]:
            pass
        case _:
            return None
    match lhs, rhs:
        case (["sym", name], ["add", *terms]) | (["add", *terms], ["sym", name]):
            if (
                name not in ("x", "y")
                or terms.count(["sym", name]) != 1
                or not 2 <= len(terms) <= 3
            ):
                return None
        case _:
            return None
    for term in terms:
        match term:
            case ["sym", _]:
                if term != ["sym", name]:
                    return None
            case ["int", value] if type(value) is int and abs(value) < 2**80:
                pass
            case ["rat", 1 | -1, 2] | ["float", "3.14159", None] | ["float", "0.1", 60]:
                pass
            case _:
                return None
    # The finite translate leaves +oo unchanged regardless of the exact
    # rounding of the finite offset. Inspect both original operands, not
    # a comparison built by the eager equality constructor.
    operands = [build(t, m) for t in (lhs, rhs)]
    args = [m.srepr(v) for v in operands]
    if result in (["Equality", args], ["Equality", args[::-1]]):
        return good()
    if result == ["BooleanFalse", []]:
        return bad(
            "constructor-affine-equality-loses-infinity",
            **{name: "oo"},
            expected=True,
            returned=False,
        )
    return None


def _nested_affine_args(m, desc, result):
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    def signature(expr):
        return [expr.func.__name__, [m.srepr(a) for a in expr.args]]

    match desc:
        case [
            "bool",
            "Or",
            [
                "bool",
                "Equivalent",
                ["rel", "Ne", ["sym", "z"], ["div", ["const", "E"], ["sym", "x"]]],
                ["rel", "Ge", ["int", 1], ["mul", ["sym", "z"], ["sym", "y"]]],
                ["rel", "Eq", ["add", ["int", 2], ["sym", "y"]], ["sym", "y"]],
            ],
            [
                "bool",
                "Not",
                [
                    "rel",
                    "Ne",
                    ["fn", "exp", ["sym", "p"]],
                    ["sub", ["int", n], ["rat", -1, 2]],
                ],
            ],
        ] if n in (99, 100):
            x, y, z, p = (build(["sym", name], m) for name in ("x", "y", "z", "p"))
            outer = m.Eq(m.exp(p), n + m.S.Half)
            a = m.Ne(z, m.E / x)
            b = m.Ge(1, z * y)
            c = m.Eq(2 + y, y, evaluate=False)
            if result == signature(m.Or(outer, m.Equivalent(a, b, c))):
                return good()
            if result == signature(
                m.Or(outer, m.And(m.Lt(1, z * y), m.Eq(z, m.E / x)))
            ):
                # z*y=-oo, z != E/x and y+2=y, so all members of
                # the equivalence are true. The other disjunct is false.
                return bad(
                    "constructor-affine-equality-flips-equivalence",
                    x=1,
                    y="oo",
                    z=-1,
                    p=1,
                    expected=True,
                    returned=False,
                )

        case [
            "bool",
            "Xor",
            [
                "bool",
                "And",
                [
                    "rel",
                    "Gt",
                    ["pow", ["int", 18446744073709551617], ["rat", n, 3]],
                    ["div", ["sym", "y"], ["sym", "x"]],
                ] as cmp,
                [
                    "rel",
                    "Ne",
                    ["sub", ["float", "1e-20", 60], ["sym", "x"]],
                    ["neg", ["sym", "x"]],
                ],
            ],
            [
                "rel",
                "Eq",
                ["add", ["sym", "q"], ["sym", "x"], ["sym", "q"]],
                ["fn", "sqrt", ["sym", "x"]],
            ],
        ] if n in (7, 9):
            x, q = (build(["sym", name], m) for name in ("x", "q"))
            threshold = build(cmp, m)
            eq = m.Eq(2 * q + x, m.sqrt(x), evaluate=False)
            ne = m.Ne(m.Float("1e-20", 60) - x, -x, evaluate=False)
            if result == signature(m.Xor(m.And(threshold, ne), eq)):
                return good()
            if result == signature(m.Xor(threshold, eq)):
                # x=oo makes the first inequality true, Ne false,
                # and Eq true. Dropping Ne flips the outer Xor.
                return bad(
                    "constructor-affine-ne-flips-xor",
                    x="oo",
                    y=1,
                    q=0,
                    expected=True,
                    returned=False,
                )
        case [
            "bool",
            "Equivalent",
            [
                "bool",
                "Xor",
                [
                    "rel",
                    "Gt",
                    ["div", ["float", "-2.5", 30], ["float", "-2.5", None]],
                    ["add", ["sym", "x"], ["int", -1]],
                ] as cmp,
                [
                    "rel",
                    "Ne",
                    ["add", ["rat", n, 4], ["sym", "x"], ["int", 2]],
                    ["add", ["rat", -1, 2], ["const", "E"], ["sym", "x"]],
                ],
                ["sym", "y"],
            ],
            ["bool", "Equivalent", ["bconst", "true"], ["sym", "z"]],
            ["bool", "Implies", ["bconst", "false"], ["sym", "x"]],
        ] if n in (2, 3):
            x, y, z = (build(["sym", name], m) for name in ("x", "y", "z"))
            threshold = build(cmp, m)
            ne = m.Ne(x + 2 + m.Rational(n, 4), x + m.E - m.S.Half, evaluate=False)
            if result == signature(m.And(z, m.Xor(y, threshold, ne))):
                return good()
            if result == signature(m.And(z, m.Not(m.Xor(y, threshold)))):
                # At x=oo, both comparisons are false. The enclosing
                # equivalence with True becomes a conjunction.
                return bad(
                    "constructor-affine-ne-flips-equivalence",
                    x="oo",
                    y=False,
                    z=True,
                    expected=False,
                    returned=True,
                )
    return None


def affine_free_symbols(m, desc, expr, result):
    """Certify constructor provenance, not a different free_symbols contract."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    y = build(["sym", "y"], m)
    p = build(["sym", "p"], m)
    witness = {"y": "oo", "p": 1}
    match desc:
        case [
            "bool",
            "Equivalent",
            [
                "bool",
                "ITE",
                ["sym", "y"],
                [
                    "rel",
                    "Ge",
                    ["sub", ["float", "-2.5", None], ["sym", "c"]],
                    ["sym", "y"],
                ],
                [
                    "rel",
                    "Lt",
                    ["int", 3],
                    ["fn", "chebyshevt", ["float", "0.1", 60], ["sym", "c"]],
                ],
            ] as branch,
            ["bool", "Implies", ["bconst", "true"], ["sym", "x"]],
            [
                "bool",
                "Or",
                [
                    "rel",
                    "Ne",
                    ["add", ["sym", "x"], ["rat", 2, 3]],
                    ["add", ["sym", "x"], ["sym", "x"]],
                ],
                [
                    "rel",
                    "Ne",
                    ["mul", ["int", 1], ["sym", "z"]],
                    ["add", ["sym", "p"], ["int", n], ["sym", "z"]],
                ],
            ],
        ] if n in (6, 8):
            x, c, z = (build(["sym", name], m) for name in ("x", "c", "z"))
            consequent = build(branch, m)
            guard = m.Or(
                m.Ne(x + m.Rational(2, 3), 2 * x, evaluate=False),
                m.Ne(z, p + n + z, evaluate=False),
            )
            # The first comparison is true at both Boolean encodings
            # of x. Hence the guard can be dropped on the source truth
            # domain, but free_symbols remains a structural query of
            # the actual input, not a test of semantic dependence.
            if (expr, result) in (
                (m.Equivalent(x, consequent, guard), {c, p, x, y, z}),
                (m.And(x, consequent), {c, x, y}),
            ):
                return {**good(), "scope": "typed-boolean-constructor-symbols"}
            return None
        case ["rel", "Eq", ["sub", ["sym", "y"], ["const", "I"]], ["sym", "y"]]:
            lhs, rhs = y - m.I, y
            expected = m.true
            symbols = {y}
            witness = {"y": "zoo"}
        case [
            "bool",
            "Xor",
            [
                "bool",
                "Xor",
                [
                    "rel",
                    "Eq",
                    ["neg", ["sym", "k"]],
                    ["mul", ["sym", "x"], ["sym", "k"]],
                ],
                ["bconst", "true"],
                ["bconst", "true"],
            ],
            [
                "bool",
                "Implies",
                ["sym", "x"],
                [
                    "rel",
                    "Eq",
                    ["fn", "sqrt", ["float", "0.1", None]],
                    ["pow", ["sym", "o"], ["int", n]],
                ],
            ],
            [
                "bool",
                "Implies",
                ["rel", "Ne", ["sub", ["sym", "y"], ["sym", "o"]], ["sym", "y"]],
                ["bconst", "false"],
            ],
        ] if n in (1, 3):
            x, k, o = (build(["sym", name], m) for name in ("x", "k", "o"))
            base = m.Xor(m.Not(x), m.Eq(-k, k * x, evaluate=False))
            guard = m.Eq(y - o, y, evaluate=False)
            if expr == m.Xor(base, guard) and result == {x, k, o, y}:
                # sqrt(Float(0.1)) lies strictly between 0 and 1,
                # whereas the odd integer's first or third power is integral.
                return good()
            if expr == base and result == {x, k}:
                # Specialize k=0 before interpreting x as Boolean.
                # The dropped guard is true at y=oo, o=1 and flips XOR.
                return bad(
                    "free-symbols-affine-parity-loss",
                    k=0,
                    x=True,
                    y="oo",
                    o=1,
                    expected=False,
                    returned=True,
                )
            return None

        case [
            "rel",
            "Eq",
            ["add", ["sym", "p"], ["sym", "y"]],
            ["sub", ["sym", "y"], ["int", n]],
        ] if n in (0, 2):
            lhs, rhs = p + y, y - n
            expected = m.true
            symbols = {p, y}
        case [
            "bool",
            "Xor",
            [
                "rel",
                "Ge",
                ["pow", ["const", "-oo"], ["int", n]],
                ["pow", ["sym", "p"], ["int", 1]],
            ],
            ["rel", "Eq", ["sym", "y"], ["add", ["const", "E"], ["sym", "y"]]],
        ] if n in (3, 4):
            lhs, rhs = y, m.E + y
            expected = m.true if n == 3 else m.false
            symbols = {y}
        case [
            "bool",
            "And",
            [
                "bool",
                "And",
                ["rel", "Eq", ["sym", "x"], ["add", ["sym", "x"], ["rat", 3, 4]]],
                [
                    "rel",
                    "Le",
                    ["fn", "exp", ["sym", "k"]],
                    ["mul", ["const", "GoldenRatio"], ["const", "E"]],
                ],
            ],
            ["bool", "Not", ["sym", "z"]],
            [
                "bool",
                "Not",
                [
                    "rel",
                    "Gt",
                    ["mul", ["int", 10], ["int", 0]],
                    ["div", ["int", n], ["sym", "o"]],
                ],
            ],
        ] if n in (2**64, 2**64 + 1):
            x, z, k, odd = (build(["sym", name], m) for name in ("x", "z", "k", "o"))
            # At the witness, 1 <= phi*e and 0 <= n/1.
            expected = m.true
            witness = {"x": "oo", "k": 0, "o": 1, "z": False}
            symbols = {x, z, k, odd}
            forms = (
                m.And(
                    m.Eq(x, x + m.Rational(3, 4), evaluate=False),
                    m.Le(m.exp(k), m.GoldenRatio * m.E),
                    m.Not(z),
                    m.Le(0, n / odd),
                ),
            )
        case [
            "bool",
            "ITE",
            [
                "bool",
                "And",
                ["sym", "z"],
                ["rel", "Le", ["fn", "cos", ["sym", "p"]], ["fn", "Abs", ["int", 2]]],
            ],
            ["bool", "Or", ["bconst", "true"], ["sym", "z"]],
            [
                "bool",
                "Implies",
                ["rel", "Gt", ["sym", "y"], ["int", 12]],
                ["rel", "Ne", ["add", ["sym", "x"], ["int", n]], ["sym", "x"]],
            ],
        ] if n in (-1, 1):
            x, z = (build(["sym", name], m) for name in ("x", "z"))
            # z=False selects the implication; y=13 makes its
            # antecedent true and x=oo makes its inequality false.
            expected = m.false
            witness = {"x": "oo", "y": 13, "p": 1, "z": False}
            symbols = {x, y, p, z}
            forms = (
                m.ITE(
                    m.And(z, m.Le(m.cos(p), 2)),
                    m.true,
                    m.Implies(m.Gt(y, 12), m.Ne(x + n, x, evaluate=False)),
                ),
            )

        case [
            "bool",
            "And",
            [
                "bool",
                "Equivalent",
                [
                    "rel",
                    "Eq",
                    ["add", ["sym", "p"], ["sym", "r"], ["sym", "y"]],
                    ["pow", ["int", 10], ["sym", "x"]],
                ],
                [
                    "rel",
                    "Lt",
                    ["sym", "x"],
                    ["div", ["float", "0.1", 60], ["sym", "y"]],
                ],
            ],
            ["rel", "Eq", ["sym", "x"], ["sub", ["sym", "x"], ["rat", n, 3]]],
        ] if n in (7, 8):
            x, r = (build(["sym", name], m) for name in ("x", "r"))
            forms = (
                m.And(
                    m.Equivalent(
                        m.Eq(p + r + y, 10**x), m.Lt(x, m.Float("0.1", 60) / y)
                    ),
                    m.Eq(x, x - m.Rational(n, 3), evaluate=False),
                ),
            )
            symbols = {x, r, p, y}
            # Both sides of the equivalence are false at the witness,
            # while the finite shift leaves the infinite x unchanged.
            expected = m.true
            witness = {"x": "oo", "y": 1, "p": 1, "r": 0}
        case [
            "bool",
            "Implies",
            [
                "bool",
                "ITE",
                [
                    "rel",
                    "Lt",
                    ["add", ["sym", "p"], ["int", 4]],
                    ["sub", ["sym", "m"], ["float", "3.14159", None]],
                ],
                ["sym", "y"],
                ["sym", "z"],
            ] as left,
            [
                "bool",
                "ITE",
                ["rel", "Ne", ["sym", "x"], ["sub", ["sym", "x"], ["int", -2]]],
                [
                    "rel",
                    "Ne",
                    ["fn", "besselj", ["int", 6], ["sym", "k"]],
                    ["pow", ["sym", "y"], ["int", n]],
                ] as branch,
                ["bconst", "false"],
            ],
        ] if n in (-1, 0):
            x, k, j, z = (build(["sym", name], m) for name in ("x", "k", "m", "z"))
            antecedent, active = build(left, m), build(branch, m)
            guard = m.Ne(x, x + 2, evaluate=False)
            preserved = m.Implies(antecedent, m.ITE(guard, active, m.false))
            if expr == preserved and result == {x, k, j, z, y, p}:
                return good()
            if expr == m.Implies(antecedent, active) and result == {k, j, z, y, p}:
                # With m=0 the antecedent selects z=True. At x=oo
                # the guard is false, not true. The incorrectly
                # selected branch has J_6(0)=0 and y**n=1 instead.
                return bad(
                    "free-symbols-affine-ite-branch-loss",
                    x="oo",
                    m=0,
                    z=True,
                    y=1,
                    p=1,
                    k=0,
                    expected=False,
                    returned=True,
                )
            return None
        case [
            "bool",
            "ITE",
            [
                "bool",
                "Or",
                [
                    "rel",
                    "Ne",
                    ["add", ["float", "1e-20", None], ["sym", "x"], ["int", n]],
                    ["add", ["sym", "x"], ["const", "E"]],
                ],
                [
                    "rel",
                    "Gt",
                    ["mul", ["sym", "z"], ["const", "GoldenRatio"]],
                    ["mul", ["rat", 3, 4], ["sym", "x"]],
                ] as threshold,
            ],
            [
                "bool",
                "Equivalent",
                [
                    "rel",
                    "Gt",
                    ["fn", "exp", ["float", "-0.0", None]],
                    ["mul", ["float", "1.0", 5], ["sym", "y"]],
                ],
                [
                    "rel",
                    "Le",
                    ["sub", ["sym", "p"], ["rat", -5, 6]],
                    ["fn", "cosh", ["sym", "x"]],
                ],
                ["sym", "y"],
            ] as active_desc,
            [
                "rel",
                "Ge",
                ["fn", "cos", ["sym", "k"]],
                ["mul", ["sym", "y"], ["rat", 1, 3]],
            ] as fallback_desc,
        ] if n in (4, 5):
            x, z, k = (build(["sym", name], m) for name in ("x", "z", "k"))
            a = build(["add", ["float", "1e-20", None], ["sym", "x"], ["int", n]], m)
            guard = m.Or(m.Ne(a, x + m.E, evaluate=False), build(threshold, m))
            active = build(active_desc, m)
            fallback = build(fallback_desc, m)
            if expr == m.ITE(guard, active, fallback) and result == {x, y, z, k, p}:
                return good()
            if expr == active and result == {x, y, p}:
                # At x=oo,z=0 both guard disjuncts are false. With
                # y=0 the selected fallback is true at k=0 and false
                # at k=2, since pi/2 < 2 < pi. No evaluation of the
                # unselected Boolean branch (which uses y) is needed.
                return bad(
                    "free-symbols-affine-ite-branch-loss",
                    x="oo",
                    y=0,
                    z=0,
                    p=1,
                    k=[0, 2],
                    expected=[True, False],
                    returned="independent of k",
                )
            return None
        case _:
            return None
    if desc[:2] in (["rel", "Eq"], ["bool", "Xor"]):
        held = (m.Eq(lhs, rhs, evaluate=False), m.Eq(rhs, lhs, evaluate=False))
        forms = tuple(m.Not(e) for e in held) if desc[0] == "bool" and n == 4 else held
    if expr in forms and result == symbols:
        return good()
    if expr is not expected and expr in (m.true, m.false) and result == set():
        # At the witness, the affine operands are both +oo. The
        # enclosing Boolean operations give the truth value above.
        return bad(
            "free-symbols-affine-constructor-loss",
            **witness,
            expected=expected is m.true,
            returned=expr is m.true,
        )
    return None


def piecewise_assumption_provenance(m, desc, expr, result):
    """Distinguish misconstructed Piecewise from predicate traversal errors."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_ops import ASSUMPTIONS

    if not isinstance(result, list) or len(result) != len(ASSUMPTIONS):
        return None
    facts = dict(zip(ASSUMPTIONS, result))
    x, z = (build(["sym", name], m) for name in ("x", "z"))
    match desc:
        case [
            "add",
            [
                "pw",
                ["sym", "z"],
                ["rel", "Eq", ["add", ["sym", "x"], ["rat", -1, 2]], ["sym", "x"]],
                ["float", "2.0e+10", None],
            ],
            [
                "div",
                ["fn", "bessely", ["sym", "k"], ["sym", "c"]],
                ["sym", "y"],
            ] as shift,
        ]:
            default = m.Float("2.0e+10")
            other = build(shift, m)
            held = other + m.Piecewise(
                (z, m.Eq(x - m.S.Half, x, evaluate=False)), (default, True)
            )
            if expr == other + default and facts["is_polynomial_x"] is True:
                # The predicate is correct for the collapsed tree but the
                # point x=oo takes the other branch in the original tree.
                return bad(
                    "assumptions-lost-piecewise-provenance",
                    x="oo",
                    z=0,
                    k=0,
                    c=1,
                    y=1,
                    difference="20000000000",
                )
        case [
            "add",
            ["float", "0.1", None],
            [
                "pw",
                ["div", ["const", "I"], ["float", "-0.0", 30]],
                [
                    "rel",
                    "Ne",
                    ["add", ["sym", "x"], ["int", n]],
                    ["sub", ["sym", "x"], ["int", -1]],
                ],
                ["div", ["rat", 7, 3], ["sym", "z"]],
            ],
        ] if n in (4, 5):
            guard = m.Ne(x + n - 1, x, evaluate=False)
            held = m.Float("0.1") + m.Piecewise(
                (m.zoo, guard), (m.Rational(7, 3) / z, True)
            )
            if expr == m.zoo and facts["is_infinite"] is True:
                # At x=oo the inequality is false and z=1 gives a
                # finite fallback, not complex infinity.
                return bad(
                    "assumptions-lost-piecewise-provenance",
                    x="oo",
                    z=1,
                    expected_finite=True,
                    returned_infinite=True,
                )
        case _:
            return None
    certain = {name: value for name, value in facts.items() if value is not None}
    if expr == held and certain == {
        "is_commutative": True,
        "is_number": False,
        "is_polynomial_x": False,
    }:
        # The retained piecewise tree is commutative, contains symbols,
        # and is not a polynomial in x by the structural predicate.
        return {**good(), "scope": "retained-piecewise-assumption-provenance"}
    return None


def gamma_pole_guard_derivative(m, desc, variable, result):
    """Certify the derivative on finite germs where the guard is defined."""
    from just.fuzzing._fuzz_extended_checks import good
    from just.fuzzing._fuzz_gen import build

    match (variable, desc):
        case (
            "x",
            [
                "pw",
                ["sym", "e"],
                [
                    "rel",
                    "Ne",
                    [
                        "add",
                        ["fn", "gamma", ["mul", ["sym", "x"], ["int", 0]]],
                        [
                            "add",
                            ["fn", "gamma", ["sym", "x"]],
                            ["mul", ["float", "0.1", 60], ["sym", "y"]],
                        ],
                        ["sym", "x"],
                    ],
                    ["sym", "x"],
                ],
                [
                    "add",
                    [
                        "mul",
                        ["add", ["sym", "r"], ["sym", "y"]],
                        ["fn", "log", ["int", k]],
                    ],
                    [
                        "fn",
                        "besseli",
                        ["mul", ["sym", "x"], ["sym", "m"], ["int", 1]],
                        ["sub", ["sym", "p"], ["sym", "x"]],
                    ],
                ],
            ],
        ) if k in (1, 3):
            x, y = (build(["sym", name], m) for name in ("x", "y"))
            guard = m.Ne(
                x, x + m.Float("0.1", 60) * y + m.gamma(x) + m.zoo, evaluate=False
            )
            # Off the poles of gamma(x), gamma(0) contributes zoo to
            # a sum of otherwise finite terms. Its comparison with
            # finite x is always unequal, on a whole neighborhood.
            # No derivative of the unreachable fallback is needed.
            if result == 0 or (
                result.func == m.Piecewise
                and len(result.args) == 2
                and result.args[0].expr == 0
                and result.args[0].cond == guard
                and result.args[1].cond is m.true
            ):
                return {**good(), "scope": "finite-defined-derivative-germ"}
    return None
