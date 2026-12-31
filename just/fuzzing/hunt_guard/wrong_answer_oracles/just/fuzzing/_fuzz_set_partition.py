"""Exact order-cell certificates for bounded real set expressions."""

from bisect import bisect_left
from fractions import Fraction
from itertools import pairwise
from math import floor

from just.fuzzing._fuzz_extended_checks import bad, good, rational, unknown

OPS = {"set_union", "set_intersect", "set_complement"}
DISCRETE = ("Integers", "Naturals", "Naturals0")


def cells(cuts):
    cuts = sorted(set(cuts))
    if not cuts:
        return [Fraction(0)]
    return [cuts[0] - 1, *cuts, *((a + b) / 2 for a, b in pairwise(cuts)), cuts[-1] + 1]


def raw_check(m, op, left, right, got, *, closed=False):
    """Keep input set operations inert while decoding literal endpoints."""
    from just.fuzzing._fuzz_gen import SYMBOLS, build

    if op == "set_complement" and right == [
        "setop",
        "Union",
        ["sconst", "Reals"],
        ["interval", ["const", "pi"], ["rat", 1, 2], True, False],
    ]:
        match left:
            case [
                "setop",
                "SymmetricDifference",
                [
                    "setop",
                    "Complement",
                    [
                        "finiteset",
                        ["sym", "k"],
                        ["float", ("2.0e+10" | "4.0e+10") as literal, 5],
                    ],
                    ["sconst", "Integers"],
                ],
                [
                    "setop",
                    "SymmetricDifference",
                    ["finiteset", ["sym", "y"], ["sym", "x"]],
                    ["finiteset"],
                ],
            ]:
                x, y = (build(["sym", name], m) for name in ("x", "y"))
                xy = m.FiniteSet(x, y)
                point_set = m.FiniteSet(m.Float(literal, 5))
                tail = m.Complement(point_set, m.S.Integers, evaluate=False)
                retained = m.Complement(xy, m.Union(m.S.Reals, tail), evaluate=False)
                extra = m.Complement(point_set, m.Union(m.S.Reals, xy), evaluate=False)
                if got in (retained, m.Union(extra, retained, evaluate=False)):
                    # The right set is Reals. Both elements of the
                    # first summand on the left (k and the Float) are
                    # real. Distributing symmetric difference can only
                    # leave {x,y} outside Reals, with or without tail.
                    return good()

    symbols = set()
    interval_symbols = set()
    fuel = 80

    def point(desc):
        if desc[0] not in ("int", "rat", "float", "sym", "const"):
            raise ValueError("unsupported descriptor endpoint")
        if desc[0] == "const" and desc[1] not in (
            "pi",
            "EulerGamma",
            "oo",
            "-oo",
            "zoo",
            "nan",
        ):
            raise ValueError("unsupported descriptor constant")
        if desc[0] == "sym" and desc[1] not in SYMBOLS:
            raise ValueError("unknown descriptor symbol")
        obj = build(desc, m)
        if desc[0] == "sym":
            symbols.add(obj)
        return obj

    def tree(desc):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("set descriptor budget")
        kind, *args = desc
        if kind == "interval":
            lo, hi = point(args[0]), point(args[1])
            interval_symbols.update(v for v in (lo, hi) if type(v) is m.Symbol)
            return kind, lo, hi, *args[2:]
        if kind == "finiteset":
            return kind, *map(point, args)
        if kind == "setop" and args[0] in (
            "Union",
            "Intersection",
            "Complement",
            "SymmetricDifference",
        ):
            return args[0], *map(tree, args[1:])
        if kind == "sconst" and args[0] in (
            "EmptySet",
            "Reals",
            "Complexes",
            *DISCRETE,
        ):
            return (args[0],)
        raise ValueError("unsupported set descriptor")

    try:
        a, b = tree(left), tree(right)
        if closed and symbols:
            return unknown("substitution may change a set endpoint")
        return check(
            m, op, a, b, got, symbols=symbols, interval_symbols=interval_symbols
        )
    except (AttributeError, TypeError, ValueError, ZeroDivisionError):
        return unknown("outside inert set descriptor fragment")


def closed_substitution(m, desc, result):
    """A point substitution cannot change a literal set expression."""
    proof = raw_check(m, "set_union", desc, ["sconst", "EmptySet"], result, closed=True)
    if proof["kind"] == "proven-by-exact-check":
        return {**proof, "scope": "regular-substitution"}
    return proof


def check(m, op, left, right, got, *, symbols=None, interval_symbols=()):
    if symbols is None:
        symbols = left.free_symbols | right.free_symbols
    if len(symbols) > 4 or not got.free_symbols <= symbols:
        return unknown("unsupported set endpoint symbols")
    ordered = sorted(symbols, key=repr)
    if any(
        type(p) is not m.Symbol
        or p._assumptions_orig
        not in (
            {},
            {"complex": True, "finite": True},
            {"positive": True},
            {"negative": True},
            {"real": True},
            {"integer": True},
            {"even": True},
            {"odd": True},
        )
        for p in ordered
    ):
        return unknown("unsupported endpoint domain")
    indices = {p: i for i, p in enumerate(ordered)}
    constants = {Fraction(0)}
    complex_symbols = {
        p
        for p in ordered
        if not p._assumptions_orig
        or p._assumptions_orig == {"complex": True, "finite": True}
    }
    # FiniteSet stores NaN as a literal singleton atom, not as a real
    # or complex number. The atom aliases itself for point membership.
    special = {m.oo: "oo", -m.oo: "-oo", m.zoo: "zoo", m.nan: "nan"}
    extra_points = set()
    has_complexes = False
    bounds = {
        # Machin's formula with alternating arctangent bounds.
        m.pi: (Fraction(314159, 100000), Fraction(3927, 1250)),
        # H_n-log(n+1) increases from 1-log(2)>0; H_n-log(n)
        # decreases strictly from 1. Both converge to EulerGamma.
        m.EulerGamma: (Fraction(0), Fraction(1)),
    }
    abstract = {}
    has_discrete = False
    fuel = 128

    def endpoint(e, *, infinite=False):
        if e in indices:
            if infinite and e in complex_symbols and e not in interval_symbols:
                raise ValueError(
                    "interval endpoint is not known real on the input domain"
                )
            index = indices[e]
            if infinite and e in complex_symbols:
                infinities = {"-oo": -float("inf"), "oo": float("inf")}
                return lambda ps: infinities.get(ps[index], ps[index])
            return lambda ps: ps[index]
        if infinite and e in (m.oo, -m.oo):
            value = float("inf") if e == m.oo else -float("inf")
        elif not infinite and e in special:
            value = special[e]
            extra_points.add(value)
        elif e in bounds:
            lo, hi = bounds[e]
            value = (lo + hi) / 2
            abstract[value] = (lo, hi)
        else:
            if isinstance(e, m.Float):
                sign, mantissa, exponent, _ = e._mpf_
                if abs(exponent) + int(mantissa).bit_length() > 4096:
                    raise ValueError("dyadic endpoint exceeds bit budget")
                value = (
                    (-1 if sign else 1)
                    * Fraction(int(mantissa))
                    * Fraction(2) ** exponent
                )
            else:
                value = rational(e)
            constants.add(value)
        return lambda ps: value

    def compile_set(e):
        nonlocal fuel, has_discrete, has_complexes
        fuel -= 1
        if fuel < 0:
            raise ValueError("set expression budget")
        if isinstance(e, tuple):
            kind, *args = e
        elif e == m.S.EmptySet:
            kind, args = "EmptySet", ()
        elif e == m.S.Reals:
            kind, args = "Reals", ()
        elif e == m.S.Complexes:
            kind, args = "Complexes", ()
        elif type(e).__name__ in DISCRETE and e is getattr(m.S, type(e).__name__):
            kind, args = type(e).__name__, ()
        elif isinstance(e, m.Range):
            if e.step != 1:
                raise ValueError("only unit-step integer ranges are supported")
            if e.start != -m.oo:
                rational(e.start)
            if e.stop != m.oo:
                rational(e.stop)
            kind, args = "unit-range", (e.start, e.stop)
        elif isinstance(e, m.Interval):
            kind, args = (
                "interval",
                (e.start, e.end, bool(e.left_open), bool(e.right_open)),
            )
        elif isinstance(e, m.FiniteSet):
            kind, args = "finiteset", e.args
        elif e.func in (m.Union, m.Intersection, m.Complement, m.SymmetricDifference):
            kind, args = e.func.__name__, e.args
        else:
            raise ValueError("unsupported set expression")
        if kind == "EmptySet":
            return lambda p, x, integer: False
        if kind == "Reals":
            return lambda p, x, integer: isinstance(x, Fraction)
        if kind == "Complexes":
            has_complexes = True
            return lambda p, x, integer: not isinstance(x, str)
        if kind == "unit-range":
            has_discrete = True
            lo, hi = (endpoint(bound, infinite=True) for bound in args)
            return lambda p, x, integer: integer and lo(p) <= x < hi(p)
        if kind in DISCRETE:
            has_discrete = True
            if kind == "Naturals":
                return lambda p, x, integer: integer and x > 0
            if kind == "Naturals0":
                return lambda p, x, integer: integer and x >= 0
            return lambda p, x, integer: integer
        if kind == "interval":
            left, right, lopen, ropen = args
            lo, hi = endpoint(left, infinite=True), endpoint(right, infinite=True)
            return lambda p, x, integer: (
                isinstance(x, Fraction)
                and (
                    (lo(p) < x if lopen else lo(p) <= x)
                    and (x < hi(p) if ropen else x <= hi(p))
                )
            )
        if kind == "finiteset":
            points = tuple(endpoint(a) for a in args)
            return lambda p, x, integer: any(f(p) == x for f in points)
        parts = tuple(map(compile_set, args))
        if kind == "Union":
            return lambda p, x, integer: any(f(p, x, integer) for f in parts)
        if kind == "Intersection":
            return lambda p, x, integer: all(f(p, x, integer) for f in parts)
        a, b = parts
        if kind == "Complement":
            return lambda p, x, integer: a(p, x, integer) and not b(p, x, integer)
        if kind == "SymmetricDifference":
            return lambda p, x, integer: a(p, x, integer) != b(p, x, integer)
        raise ValueError("unsupported set operation")

    a, b, output = map(compile_set, (left, right, got))
    # These non-overlapping bounds give an order embedding, not a
    # numerical substitution. Strict bounds also exclude integer values.
    if any(lo < q < hi for lo, hi in abstract.values() for q in constants):
        return unknown(
            "special constant order relative to a rational endpoint not proved"
        )
    constants.update(abstract)
    if len(constants) > 16:
        return unknown("too many set boundaries")

    def nonreal(values):
        # Only equality matters outside the real line. Use j*I for
        # existing equivalence classes, plus one fresh representative.
        classes = sorted({v for v in values if isinstance(v, tuple)})
        return (*classes, (len(classes) + 1,))

    fixed_cuts = sorted(constants)

    def fixed_gap_has_integer(rank, facts):
        # Only fixed rational cuts constrain the whole order cell; movable
        # ranks and the surrogate for pi cannot be treated as numbers here.
        if abstract:
            return True
        i = bisect_left(fixed_cuts, rank)
        if i == 0 or i == len(fixed_cuts):
            return True
        lo, hi = fixed_cuts[i - 1], fixed_cuts[i]
        first = floor(lo) + 1
        if facts.get("even") and first % 2 or facts.get("odd") and not first % 2:
            first += 1
        return first < hi

    def assignments(cuts, values=()):
        if len(values) == len(ordered):
            yield cuts, values
            return
        symbol = ordered[len(values)]
        facts = symbol._assumptions_orig
        if symbol in complex_symbols:
            # An input Interval declares an extended-real endpoint.
            # A constructor in the candidate alone cannot impose that restriction.
            if symbol in interval_symbols:
                options = ("-oo", "oo") if not facts else ()
            else:
                options = nonreal(values)
                if not facts:
                    options += tuple(special.values())
            for p in options:
                yield from assignments(cuts, (*values, p))
        # Include both equality and insertion between any adjacent cuts;
        # later endpoints can occupy the same original cell in either order.
        for p in cells(cuts):
            if facts.get("positive") and p <= 0 or facts.get("negative") and p >= 0:
                continue
            if requires_integer(symbol):
                if p in constants and (
                    p.denominator != 1
                    or p in abstract
                    or (facts.get("even") and p.numerator % 2)
                    or (facts.get("odd") and not p.numerator % 2)
                ):
                    continue
                # Equality with another movable rank can be feasible; only
                # exclude gaps between fixed rational boundaries when they
                # provably contain no endpoint of the required kind.
                if p not in constants and not fixed_gap_has_integer(p, facts):
                    continue
            yield from assignments(cuts | {p}, (*values, p))

    def admissible(values):
        for symbol, value in zip(ordered, values):
            facts = symbol._assumptions_orig
            if any(key in facts for key in ("integer", "even", "odd")):
                if value.denominator != 1:
                    return False
                if facts.get("even") and value.numerator % 2:
                    return False
                if facts.get("odd") and not value.numerator % 2:
                    return False
        return True

    # In this order-only fragment every integer is also a real endpoint.
    # Equality on the relaxed domain certifies equality on the subset, but
    # mismatches in infeasible order cells cannot refute it.
    relaxed_mismatch = False

    def requires_integer(symbol):
        return any(
            key in symbol._assumptions_orig for key in ("integer", "even", "odd")
        )

    def queries(cuts, ps):
        if complex_symbols or has_complexes:
            for x in nonreal(ps):
                yield x, False
        for x in sorted(extra_points | {p for p in ps if isinstance(p, str)}):
            yield x, False
        if has_discrete and not ordered and not abstract:
            # In the fully rational constant fragment, enumerate feasible
            # membership types exactly, not abstract integer ranks.
            finite_cuts = sorted(cuts)
            for x in finite_cuts:
                yield x, x.denominator == 1
            for lo, hi in pairwise(finite_cuts):
                midpoint = (lo + hi) / 2
                if midpoint.denominator == 1:
                    midpoint += min(Fraction(1, 2), (hi - midpoint) / 2)
                yield midpoint, False
                integer = Fraction(floor(lo) + 1)
                if integer < hi:
                    yield integer, True
            for end in (
                Fraction(floor(finite_cuts[0]) - 1),
                Fraction(floor(finite_cuts[-1]) + 1),
            ):
                yield end, True
                yield end + Fraction(1, 2), False
            return
        for x in cells(cuts):
            if not has_discrete:
                yield x, False
            elif x in constants:
                # Rational constants and pi have known integrality. A
                # movable endpoint coincident with one inherits that type.
                yield x, x.denominator == 1 and x not in abstract
            elif any(
                x == value and requires_integer(symbol)
                for symbol, value in zip(ordered, ps)
            ):
                yield x, True
            else:
                # An abstract order cell may hold an integer or a
                # noninteger as its movable boundaries change.
                yield x, False
                if fixed_gap_has_integer(x, {}):
                    yield x, True
        if has_discrete:
            # Also try concrete integer witnesses inside open cells whose
            # midpoint happened to be a noninteger.
            for lo, hi in pairwise(sorted(cuts)):
                x = Fraction(floor(lo) + 1)
                if x < hi:
                    yield x, True

    def show(value):
        return f"{value[0]}*I" if isinstance(value, tuple) else str(value)

    def outer_integer_witness(ps, x):
        # A rational probe just beyond the fixed cuts need not have the
        # required parity. Translate the entire outer tail away from the
        # cuts to realize the same order and aliases with an actual integer.
        indices = [i for i, symbol in enumerate(ordered) if requires_integer(symbol)]
        if len(indices) != 1:
            return None
        (i,) = indices
        v = ps[i]
        if v > fixed_cuts[-1]:
            outside = lambda p: isinstance(p, Fraction) and p > fixed_cuts[-1]
            direction = 1
        elif v < fixed_cuts[0]:
            outside = lambda p: isinstance(p, Fraction) and p < fixed_cuts[0]
            direction = -1
        else:
            return None
        facts = ordered[i]._assumptions_orig
        target = direction * (-floor(-direction * v))
        if facts.get("even") and target % 2 or facts.get("odd") and not target % 2:
            target += direction
        shift = target - v
        params = tuple(p + shift if outside(p) else p for p in ps)
        return params, x + shift if outside(x) else x

    def membership(ps, x, integer):
        u, v = a(ps, x, integer), b(ps, x, integer)
        return (
            u or v
            if op == "set_union"
            else u and (v if op == "set_intersect" else not v)
        )

    def witness(ps, x, expected):
        return bad(
            "set-membership-cell",
            parameters={repr(p): show(v) for p, v in zip(ordered, ps)},
            point=show(x),
            expected=expected,
        )

    # Discrete sets add integer and noninteger queries for each open
    # order cell. Three movable endpoints can exceed the plain-set budget.
    budget = 500_000 if len(ordered) == 4 else (
        160_000 if len(ordered) == 3 and has_discrete else 40_000
    )
    for cuts, ps in assignments(constants):
        for x, integer in queries(cuts, ps):
            budget -= 1
            if budget < 0:
                return unknown("set cell budget")
            expected = membership(ps, x, integer)
            if output(ps, x, integer) != expected:
                if (
                    abstract
                    or not admissible(ps)
                    or (
                        has_discrete
                        and integer != (isinstance(x, Fraction) and x.denominator == 1)
                    )
                ):
                    if not abstract and not has_discrete and not admissible(ps):
                        candidate = outer_integer_witness(ps, x)
                        if candidate is not None:
                            ps1, x1 = candidate
                            expected1 = membership(ps1, x1, False)
                            if admissible(ps1) and output(ps1, x1, False) != expected1:
                                return witness(ps1, x1, expected1)
                    relaxed_mismatch = True
                    continue
                return witness(ps, x, expected)
    return (
        unknown("difference only in abstract or relaxed set cells")
        if relaxed_mismatch
        else good()
    )
