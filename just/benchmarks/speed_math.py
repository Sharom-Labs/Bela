"""Bounded, inert math expressions and an independent numeric release judge.

Public source files are data. Only this grammar's numbers, symbols, operators
and allowlisted mathematical calls cross into a timing interpreter.
"""

import ast
import operator

FUNCTIONS = frozenset(
    [
        "Abs",
        "acos",
        "acot",
        "acosh",
        "asin",
        "asinh",
        "atan",
        "atan2",
        "atanh",
        "besseli",
        "besselj",
        "besselk",
        "bessely",
        "beta",
        "binomial",
        "ceiling",
        "cos",
        "cosh",
        "erf",
        "erfc",
        "Ei",
        "exp",
        "expint",
        "factorial",
        "floor",
        "gamma",
        "harmonic",
        "Integer",
        "log",
        "loggamma",
        "pi",
        "polygamma",
        "polylog",
        "Rational",
        "re",
        "im",
        "sign",
        "sin",
        "sinh",
        "sqrt",
        "tan",
        "tanh",
        "zeta",
    ]
)
FIXTURE_FUNCTIONS = frozenset(
    {"bernoulli", "hyper", "Piecewise", "Min", "Max", "Eq", "Ne", "nan", "Pow", "rf"}
)
ORDER = {
    ast.Lt: operator.lt,
    ast.LtE: operator.le,
    ast.Gt: operator.gt,
    ast.GtE: operator.ge,
}
CONSTANTS = frozenset({"E", "I", "pi", "oo", "EulerGamma", "Catalan"})
BINARY = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.Pow: operator.pow,
}


def expression(text, symbols, *, fixture=False):
    # The maintained simplification stress cases include dense polynomials
    # above the limit for expressions mined from public documents.
    if len(text) > (8192 if fixture else 4096):
        raise ValueError("expression exceeds source budget")
    node = ast.parse(text, mode="eval").body
    check(node, symbols, 0, 256 if fixture else 32, fixture)
    return node


def check(node, symbols, depth, max_depth, fixture):
    if depth > max_depth:
        raise ValueError("expression exceeds depth budget")
    recur = lambda n: check(n, symbols, depth + 1, max_depth, fixture)
    match node:
        case ast.Constant(value=value) if type(value) in {int, float}:
            return
        case ast.Name(id=name) if name in symbols or name in CONSTANTS:
            return
        case ast.BinOp(left=left, op=op, right=right) if type(op) in BINARY:
            recur(left)
            recur(right)
        case ast.UnaryOp(op=ast.UAdd() | ast.USub(), operand=operand):
            recur(operand)
        case ast.Constant(value=value) if fixture and type(value) is bool:
            return
        case ast.Name(id="nan") if fixture:
            return
        case ast.Compare(left=left, ops=[op], comparators=[right]) if (
            fixture and type(op) in ORDER
        ):
            recur(left)
            recur(right)
        case ast.Call(func=ast.Name(id="Piecewise"), args=branches, keywords=[]) if (
            fixture and 0 < len(branches) <= 32
        ):
            for branch in branches:
                match branch:
                    case ast.Tuple(elts=[value, condition]):
                        recur(value)
                        recur(condition)
                    case _:
                        raise ValueError("expected a (value, condition) pair")
        case ast.Call(
            func=ast.Name(id="hyper"),
            args=[ast.List(elts=upper), ast.List(elts=lower), z],
            keywords=[],
        ) if fixture and len(upper) <= 8 and len(lower) <= 8:
            for x in (*upper, *lower, z):
                recur(x)
        case ast.Call(
            func=ast.Name(id="Pow"),
            args=[base, power],
            keywords=[ast.keyword(arg="evaluate", value=ast.Constant(value=False))],
        ) if fixture:
            recur(base)
            recur(power)
        case ast.Call(func=ast.Name(id=name), args=args, keywords=[]) if (
            name in FUNCTIONS
            or fixture
            and name in FIXTURE_FUNCTIONS - {"hyper", "Piecewise", "nan"}
        ):
            for x in args:
                recur(x)
        case _:
            raise ValueError("not a supported mathematical expression")


def evaluate(node, ns, number):
    match node:
        case ast.Constant(value=value):
            return value if type(value) is bool else number(value)
        case ast.Name(id=name):
            return ns[name]
        case ast.BinOp(left=left, op=op, right=right):
            return BINARY[type(op)](
                evaluate(left, ns, number), evaluate(right, ns, number)
            )
        case ast.UnaryOp(op=op, operand=operand):
            value = evaluate(operand, ns, number)
            return -value if isinstance(op, ast.USub) else value
        case ast.Compare(left=left, ops=[op], comparators=[right]):
            return ORDER[type(op)](
                evaluate(left, ns, number), evaluate(right, ns, number)
            )
        case ast.Call(func=ast.Name(id="Piecewise"), args=branches) if (
            "Piecewise" not in ns
        ):
            # Numeric evaluation is lazy: an inactive branch can have a pole.
            for branch in branches:
                value, condition = branch.elts
                if evaluate(condition, ns, number):
                    return evaluate(value, ns, number)
            return ns["nan"]
        case ast.Call(func=ast.Name(id="Pow"), args=args, keywords=[_]):
            return ns["Pow"](*(evaluate(a, ns, number) for a in args), evaluate=False)
        case ast.Call(func=ast.Name(id=name), args=args):
            return ns[name](*(evaluate(a, ns, number) for a in args))
        case ast.Tuple(elts=args):  # admitted only for Piecewise branches
            return tuple(evaluate(a, ns, number) for a in args)
        case ast.List(elts=args):  # admitted only for fixture hypergeometric parameters
            return [evaluate(a, ns, number) for a in args]
        case _:
            raise ValueError("not a mathematical expression")


def operation(cas, row):
    def number(value):
        return cas.Integer(value) if type(value) is int else cas.Float(str(value))

    syms = row.get("symbols", {})
    ns = {
        name: getattr(cas, name)
        for name in FUNCTIONS | CONSTANTS | FIXTURE_FUNCTIONS
        if hasattr(cas, name)
    }
    ns.update(
        {
            name: cas.Symbol(name.removeprefix("s_"), **props)
            for name, props in syms.items()
        }
    )

    def read(text):
        node = expression(
            text, ns, fixture=row.get("corpus") in {"simplify", "known_good"}
        )
        return evaluate(node, ns, number)

    op = row["op"]
    if op == "evaluate":
        parsed = expression(row["source"], ns)
        return evaluate, (parsed, ns, number), {}
    if op == "sympify":
        expression(row["source"], ns)
        from functools import partial

        return partial(cas.sympify, locals=ns), (row["source"],), {}
    src = read(row["source"])
    if op == "identity":
        src = src - read(row["rhs"])
        return cas.simplify, (src,), {}
    if op == "apart" and "variable" in row:
        return cas.apart, (src, ns[row["variable"]]), {}
    if op in {"integrate", "definite", "limit", "diff", "summation", "solve"}:
        x = ns[row["variable"]]
        if op in {"definite", "summation"}:
            bounds = (x, read(row["lower"]), read(row["upper"]))
            return (
                getattr(cas, "integrate" if op == "definite" else op),
                (src, bounds),
                {},
            )
        if op == "limit":
            return (
                cas.limit,
                (src, x, read(row["point"])),
                {"dir": row.get("direction", "+")},
            )
        return getattr(cas, op), (src, x), {}
    return getattr(cas, op), (src,), {}


def classify(cas, answer):
    if type(answer) in {list, tuple}:
        return "collection", [str(x) for x in answer]
    held = [
        getattr(cas, kind, None)
        for kind in (
            "Integral",
            "Derivative",
            "Limit",
            "Sum",
            "Product",
            "ConditionSet",
        )
    ]
    if hasattr(answer, "has") and answer.has(*(x for x in held if x is not None)):
        return "held", str(answer)
    return "value", str(answer)


def mpmath_namespace(mp):
    alias = {
        "Abs": "fabs",
        "ceiling": "ceil",
        "Ei": "ei",
        "re": "re",
        "im": "im",
        "EulerGamma": "euler",
        "Catalan": "catalan",
        "E": "e",
        "I": "j",
        "oo": "inf",
    }
    out = {
        name: getattr(mp, alias.get(name, name))
        for name in FUNCTIONS | CONSTANTS
        if hasattr(mp, alias.get(name, name))
    }

    def bernoulli(n, *args):
        if args:
            return mp.bernpoly(n, *args)
        # The SymPy number B(1) has the opposite sign to mpmath's B(1).
        return mp.mpf("0.5") if n == 1 else mp.bernoulli(n)

    def power(base, exponent, *, evaluate=False):
        return mp.power(base, exponent)

    out.update(
        Pow=power,
        rf=mp.rf,
        Integer=mp.mpf,
        Rational=operator.truediv,
        hyper=mp.hyper,
        bernoulli=bernoulli,
        Min=min,
        Max=max,
        Eq=operator.eq,
        Ne=operator.ne,
        nan=mp.nan,
    )
    return out


def comparison_boundaries(mp, value, symbols, *trees):
    """Check literal guard boundaries as well as generic interior points."""
    aliases = {name.removeprefix("s_"): name for name in symbols}
    probes = {}
    for tree in trees:
        for node in ast.walk(tree):
            match node:
                case ast.Compare(left=left, ops=[_], comparators=[right]):
                    pass
                case ast.Call(func=ast.Name(id="Eq" | "Ne"), args=[left, right]):
                    pass
                case _:
                    continue
            for lhs, rhs in ((left, right), (right, left)):
                if not isinstance(lhs, ast.Name):
                    continue
                name = aliases.get(lhs.id, lhs.id)
                if name not in symbols:
                    continue
                try:
                    boundary = value(rhs, {})
                except (KeyError, ArithmeticError, ValueError):
                    continue
                if not mp.isfinite(boundary) or mp.im(boundary) != 0:
                    continue
                boundary = mp.re(boundary)
                props = symbols[name]
                if (
                    props.get("integer")
                    and int(boundary) != boundary
                    or props.get("positive")
                    and boundary <= 0
                    or props.get("negative")
                    and boundary >= 0
                    or props.get("nonnegative")
                    and boundary < 0
                ):
                    continue
                probes[(name, boundary)] = f"{name}={mp.nstr(boundary, 12)}"
                if len(probes) >= 12:
                    return probes
    return probes


def judge(row, kind, output):
    """High-precision corroboration, not a claim of identity on a continuum."""
    import mpmath as mp

    if kind == "held":
        return {
            "status": "held",
            "reason": "output still represents the requested operation",
        }
    if kind not in {"value", "collection"}:
        return {"status": "undecided", "reason": kind}
    symbols = row.get("symbols", {})
    allowed = set(symbols) | {k.removeprefix("s_") for k in symbols}
    ns = mpmath_namespace(mp)
    op = row["op"]

    def parse(text):
        return expression(
            text, allowed, fixture=row.get("corpus") in {"simplify", "known_good"}
        )

    def value(node, bindings):
        return evaluate(node, ns | bindings, lambda num: mp.mpf(str(num)))

    try:
        with mp.workdps(80):
            if op == "solve":
                if kind != "collection" or "expected" not in row:
                    raise ValueError("no independent root-set witness")
                roots = [value(parse(t), {}) for t in output]
                expected = [value(parse(t), {}) for t in row["expected"]]
                if sorted(roots) != sorted(expected):
                    return {
                        "status": "disagreement",
                        "reason": "root set differs from the recorded exact set",
                    }
                variable = row["variable"]
                f = parse(row["source"])
                if any(value(f, {variable: x}) != 0 for x in roots):
                    return {
                        "status": "disagreement",
                        "reason": "root fails independent substitution",
                    }
                return {
                    "status": "agrees",
                    "reason": "exact values and independent substitution",
                }
            if kind != "value":
                raise ValueError("unexpected collection shape")
            answer = parse(output)
            source = parse(row["source"])
            rhs = parse(row["rhs"]) if op == "identity" else None
            expected = (
                parse(row["expected"]) if row.get("expected") is not None else None
            )
            variable = row.get("variable")
            f_name = variable.removeprefix("s_") if variable else None
            if op == "definite" and expected is None and set(symbols) == {variable}:
                lo, hi = (value(parse(row[k]), {}) for k in ("lower", "upper"))
                if not (
                    mp.isfinite(lo) and mp.isfinite(hi) and mp.im(lo) == mp.im(hi) == 0
                ):
                    raise ValueError(
                        "independent quadrature needs finite real endpoints"
                    )
                result, error = mp.quad(
                    lambda t: value(source, {variable: t, f_name: t}),
                    [lo, hi],
                    error=True,
                    maxdegree=6,
                )
                observed = value(answer, {})
                if not all(mp.isfinite(v) for v in (result, error, observed)):
                    raise ValueError("independent quadrature or candidate is nonfinite")
                tol = mp.mpf("1e-32") * max(1, abs(result))
                if error >= tol / 10:
                    raise ValueError(
                        "independent quadrature did not converge at the requested precision"
                    )
                return {
                    "status": "agrees"
                    if abs(observed - result) <= tol
                    else "disagreement",
                    "reason": "80-digit independent quadrature on finite real bounds",
                }
            boundary_probes = (
                comparison_boundaries(mp, value, symbols, source, answer)
                if row.get("corpus") in {"simplify", "known_good"}
                else {}
            )
            seeds = ("-7/4", "-1/8", "3/8", "5/4", "11/4", "29/7")
            checks = [(seed, None) for seed in seeds] + [
                (label, boundary) for boundary, label in boundary_probes.items()
            ]
            samples, missed = 0, 0
            for i, (label, boundary) in enumerate(checks):
                seed = seeds[i % len(seeds)]
                n, d = seed.split("/")
                base = mp.mpf(n) / int(d)
                bindings = {}
                for j, (name, props) in enumerate(sorted(symbols.items())):
                    # Vary offsets with the probe as well as the symbol. A
                    # fixed offset would only check the same affine slice of
                    # a multivariate identity at every probe.
                    t = base + mp.mpf(((i + 1) * j) % 17) / 17
                    if props.get("integer"):
                        t = mp.mpf(1 + (i * (2 * j + 1) + j * j) % 19)
                    if props.get("negative"):
                        t = -abs(t)
                    elif props.get("positive") or props.get("nonnegative"):
                        t = abs(t)
                    if boundary and boundary[0] == name:
                        t = boundary[1]
                    bindings.update({name: t, name.removeprefix("s_"): t})

                def at(t, bindings=bindings):
                    return bindings | {variable: t, f_name: t}

                try:
                    if op == "integrate":
                        a = mp.diff(lambda t: value(answer, at(t)), bindings[variable])
                        b = value(source, bindings)
                    elif op == "diff":
                        a = value(answer, bindings)
                        b = mp.diff(lambda t: value(source, at(t)), bindings[variable])
                    elif op == "summation":
                        a = value(answer, bindings)
                        lo, hi = (
                            value(parse(row[k]), bindings) for k in ("lower", "upper")
                        )
                        if not (
                            lo == int(lo) and hi == int(hi) and 0 <= hi - lo <= 1024
                        ):
                            raise ValueError(
                                "independent sum needs bounded integer endpoints"
                            )
                        b = mp.fsum(
                            value(source, at(mp.mpf(j)))
                            for j in range(int(lo), int(hi) + 1)
                        )
                    elif op == "identity":
                        a = value(answer, bindings)
                        b = value(source, bindings) - value(rhs, bindings)
                    elif op in {
                        "expand",
                        "factor",
                        "simplify",
                        "cancel",
                        "together",
                        "trigsimp",
                        "apart",
                        "evaluate",
                        "sympify",
                    }:
                        b = value(source, bindings)
                        try:
                            a = value(answer, bindings)
                        except ZeroDivisionError:
                            if not boundary:
                                raise
                            a = mp.nan
                    elif expected is not None:
                        a, b = value(answer, bindings), value(expected, bindings)
                    else:
                        raise ValueError("no independent expectation for the operation")
                    if a == b and mp.isinf(a):
                        samples += 1
                    elif not (mp.isfinite(a) and mp.isfinite(b)):
                        if boundary and mp.isfinite(b):
                            return {
                                "status": "disagreement",
                                "reason": f"undefined answer at the defined boundary {label}",
                            }
                        missed += 1
                    elif abs(a - b) > mp.mpf("1e-32") * max(1, abs(a), abs(b)):
                        return {
                            "status": "disagreement",
                            "reason": f"80-digit check differs at {label}: {mp.nstr(a, 12)} versus {mp.nstr(b, 12)}",
                        }
                    else:
                        samples += 1
                except (ArithmeticError, ValueError):
                    missed += 1
            if samples >= 3 and missed <= 3:
                return {
                    "status": "agrees",
                    "reason": f"80-digit corroboration at {samples} probes",
                }
            return {
                "status": "undecided",
                "reason": f"only {samples} admissible probes",
            }
    except (ArithmeticError, TypeError, KeyError, SyntaxError, ValueError) as exc:
        return {"status": "undecided", "reason": str(exc)}
