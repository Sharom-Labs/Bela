"""Fungrim identities (MIT) to problems.

Fungrim's entries are Python calls in ``pygrim/formulas/*.py``:

    make_entry(ID("627c9c"),
        Formula(Equal(Sqrt(z), Exp(Div(1,2)*Log(z)))),
        Variables(z),
        Assumptions(Element(z, SetMinus(CC, Set(0)))))

The files are read with ``ast`` (never executed). Each ``Formula(Equal(A,
B, ...))`` whose heads all map to SymPy functions with the same definition
and branch becomes an ``identity`` problem A = B, with sample points that
satisfy the ``Assumptions`` (rejection sampling, evaluated with mpmath).
Entries using unmapped heads (sums, integrals, theta functions, ...) or
infinities are skipped and counted.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ast
import itertools
import random
from fractions import Fraction

from just.corpora._corpora_expr import Unconvertible
from just.corpora._corpora_problem import make

CONSTS = {
    "Pi": "pi", "ConstI": "I", "ConstE": "E", "ConstGamma": "EulerGamma",
    "ConstCatalan": "Catalan", "GoldenRatio": "GoldenRatio",
}  # fmt: skip

# Fungrim head -> (SymPy name, allowed argument counts).
FUNCS = {
    "Sqrt": ("sqrt", {1}), "Exp": ("exp", {1}), "Log": ("log", {1}),
    "Sin": ("sin", {1}), "Cos": ("cos", {1}), "Tan": ("tan", {1}),
    "Cot": ("cot", {1}), "Sec": ("sec", {1}), "Csc": ("csc", {1}),
    "Sinh": ("sinh", {1}), "Cosh": ("cosh", {1}), "Tanh": ("tanh", {1}),
    "Coth": ("coth", {1}), "Sech": ("sech", {1}), "Csch": ("csch", {1}),
    "Asin": ("asin", {1}), "Acos": ("acos", {1}), "Atan": ("atan", {1}),
    "Acot": ("acot", {1}), "Asinh": ("asinh", {1}), "Acosh": ("acosh", {1}),
    "Atanh": ("atanh", {1}), "Atan2": ("atan2", {2}),
    "Gamma": ("gamma", {1}), "LogGamma": ("loggamma", {1}),
    "Factorial": ("factorial", {1}), "Binomial": ("binomial", {2}),
    "RisingFactorial": ("rf", {2}), "FallingFactorial": ("ff", {2}),
    "BetaFunction": ("beta", {2}), "Erf": ("erf", {1}), "Erfc": ("erfc", {1}),
    "Erfi": ("erfi", {1}), "BesselJ": ("besselj", {2}), "BesselY": ("bessely", {2}),
    "BesselI": ("besseli", {2}), "BesselK": ("besselk", {2}),
    "AiryAi": ("airyai", {1}), "AiryBi": ("airybi", {1}),
    "RiemannZeta": ("zeta", {1}), "HurwitzZeta": ("zeta", {2}),
    "PolyLog": ("polylog", {2}), "LambertW": ("LambertW", {1, 2}),
    "Abs": ("Abs", {1}), "Re": ("re", {1}), "Im": ("im", {1}), "Arg": ("arg", {1}),
    "Sign": ("sign", {1}), "Conjugate": ("conjugate", {1}),
    "Floor": ("floor", {1}), "Ceil": ("ceiling", {1}),
    "Fibonacci": ("fibonacci", {1}), "BernoulliB": ("bernoulli", {1}),
    "BernoulliPolynomial": ("bernoulli", {2}), "BellNumber": ("bell", {1}),
    "ChebyshevT": ("chebyshevt", {2}), "ChebyshevU": ("chebyshevu", {2}),
    "LegendrePolynomial": ("legendre", {2}), "HermitePolynomial": ("hermite", {2}),
    "EllipticK": ("elliptic_k", {1}), "EllipticE": ("elliptic_e", {1}),
    "Sinc": ("sinc", {1}), "Totient": ("totient", {1}),
    "ExpIntegralEi": ("Ei", {1}), "LogIntegral": ("li", {1}),
    "SinIntegral": ("Si", {1}), "CosIntegral": ("Ci", {1}),
    "SinhIntegral": ("Shi", {1}), "CoshIntegral": ("Chi", {1}),
    "DigammaFunction": ("digamma", {1}), "StirlingS2": ("stirling", {2}),
    "PartitionsP": ("npartitions", {1}),
    # Not GCD/LCM: SymPy's gcd/lcm of symbols are polynomial ones
    # (gcd(a, b) = 1, lcm(a, b) = a*b for integer symbols a, b), not
    # Fungrim's integer GCD, so every identity judged on the symbolic form
    # failed for both engines.
}  # fmt: skip

SETS = {"CC", "RR", "ZZ", "QQ", "HH"}


class Conv:
    """AST of one formula -> SymPy code; collects symbols."""

    def __init__(self, variables):
        self.variables = set(variables)
        self.symbols = set()

    def code(self, n) -> str:
        if isinstance(n, ast.Constant) and isinstance(n.value, int):
            return f"Integer({n.value})"
        if isinstance(n, ast.Name):
            if n.id in CONSTS:
                return CONSTS[n.id]
            if n.id in self.variables:
                self.symbols.add(n.id)
                return f"s_{n.id}"
            raise Unconvertible(f"name {n.id}")
        if isinstance(n, ast.UnaryOp) and isinstance(n.op, ast.USub):
            return f"(-{self.code(n.operand)})"
        if isinstance(n, ast.BinOp):
            ops = {
                ast.Add: "+",
                ast.Sub: "-",
                ast.Mult: "*",
                ast.Div: "/",
                ast.Pow: "**",
            }
            op = ops.get(type(n.op))
            if op is None:
                raise Unconvertible("operator")
            return f"(({self.code(n.left)}) {op} ({self.code(n.right)}))"
        if isinstance(n, ast.Call) and isinstance(n.func, ast.Name):
            h, args = n.func.id, n.args
            if n.keywords:
                raise Unconvertible("keywords")
            if h == "Div" and len(args) == 2:
                return f"(({self.code(args[0])}) / ({self.code(args[1])}))"
            if h == "Pow" and len(args) == 2:
                return f"(({self.code(args[0])})**({self.code(args[1])}))"
            if h in ("Parentheses", "Brackets") and len(args) == 1:
                return self.code(args[0])
            if h == "Neg" and len(args) == 1:
                return f"(-{self.code(args[0])})"
            if h in ("Add", "Mul") and args:
                op = " + " if h == "Add" else " * "
                return "(" + op.join(self.code(a) for a in args) + ")"
            if h == "Hypergeometric2F1" and len(args) == 4:
                a, b, c, z = (self.code(x) for x in args)
                return f"hyper([{a}, {b}], [{c}], {z})"
            if h == "Hypergeometric1F1" and len(args) == 3:
                a, b, z = (self.code(x) for x in args)
                return f"hyper([{a}], [{b}], {z})"
            if h == "Hypergeometric0F1" and len(args) == 2:
                b, z = (self.code(x) for x in args)
                return f"hyper([], [{b}], {z})"
            if h == "DigammaFunction" and len(args) == 2:
                z, m = (self.code(x) for x in args)
                return f"polygamma({m}, {z})"
            if h in FUNCS:
                name, counts = FUNCS[h]
                if len(args) not in counts:
                    raise Unconvertible(f"{h} with {len(args)} arguments")
                return f"{name}({', '.join(self.code(a) for a in args)})"
            raise Unconvertible(f"head {h}")
        raise Unconvertible(f"node {type(n).__name__}")


# ------------------------------------------------------------ conditions


def _num(n):
    """An exact Fraction for a numeric constant node, else None."""
    if isinstance(n, ast.Constant) and isinstance(n.value, int):
        return Fraction(n.value)
    if isinstance(n, ast.UnaryOp) and isinstance(n.op, ast.USub):
        v = _num(n.operand)
        return -v if v is not None else None
    if (
        isinstance(n, ast.Call)
        and getattr(n.func, "id", "") == "Div"
        and len(n.args) == 2
    ):
        a, b = _num(n.args[0]), _num(n.args[1])
        return a / b if a is not None and b else None
    if isinstance(n, ast.BinOp) and isinstance(n.op, ast.Div):
        a, b = _num(n.left), _num(n.right)
        return a / b if a is not None and b else None
    return None


def _conjuncts(n):
    if isinstance(n, ast.Call) and getattr(n.func, "id", "") == "And":
        out = []
        for a in n.args:
            out += _conjuncts(a)
        return out
    return [n]


def base_domain(var, conds):
    """(kind, lo, hi): the sampling domain from ``Element(var, S)``."""
    for c in conds:
        if not (isinstance(c, ast.Call) and getattr(c.func, "id", "") == "Element"):
            continue
        if len(c.args) != 2 or getattr(c.args[0], "id", None) != var:
            continue
        return _set_domain(c.args[1])
    raise Unconvertible(f"no domain for {var}")


def _set_domain(s):
    if isinstance(s, ast.Name):
        if s.id == "CC":
            return ("complex", None, None)
        if s.id == "HH":
            return ("upper", None, None)
        if s.id == "RR":
            return ("real", None, None)
        if s.id == "ZZ":
            return ("integer", -6, 6)
        if s.id == "QQ":
            return ("real", None, None)
    if isinstance(s, ast.Call) and isinstance(s.func, ast.Name):
        h, a = s.func.id, s.args
        if h == "ZZGreaterEqual" and _num(a[0]) is not None:
            lo = int(_num(a[0]))
            return ("integer", lo, lo + 8)
        if h == "ZZLessEqual" and _num(a[0]) is not None:
            hi = int(_num(a[0]))
            return ("integer", hi - 8, hi)
        if h == "ZZBetween" and _num(a[0]) is not None and _num(a[1]) is not None:
            return ("integer", int(_num(a[0])), int(_num(a[1])))
        if h in (
            "OpenInterval",
            "ClosedInterval",
            "OpenClosedInterval",
            "ClosedOpenInterval",
        ):
            lo, hi = _bound(a[0]), _bound(a[1])
            return ("real", lo, hi)
        if h == "SetMinus":
            return _set_domain(a[0])
    raise Unconvertible("domain set")


def _bound(n):
    if isinstance(n, ast.Name) and n.id == "Infinity":
        return None
    if isinstance(n, ast.UnaryOp) and getattr(n.operand, "id", "") == "Infinity":
        return None
    if isinstance(n, ast.Name) and n.id == "Pi":
        return Fraction(355, 113)
    if isinstance(n, ast.UnaryOp) and getattr(n.operand, "id", "") == "Pi":
        return -Fraction(355, 113)
    v = _num(n)
    if v is None:
        raise Unconvertible("interval bound")
    return v


def _frac(rng, lo, hi):
    d = rng.choice((3, 5, 7, 11))
    return Fraction(rng.randint(int(lo * d), int(hi * d)), d) + Fraction(1, 97 * d)


def sample(dom, rng):
    kind, lo, hi = dom
    if kind == "integer":
        return (Fraction(rng.randint(lo, hi)), Fraction(0))
    if kind == "real":
        a = lo if lo is not None else (hi - 4 if hi is not None else Fraction(-3))
        b = hi if hi is not None else a + 4 if lo is not None else Fraction(3)
        for _ in range(20):
            v = _frac(rng, a, b)
            if (lo is None or v > lo) and (hi is None or v < hi):
                return (v, Fraction(0))
        return ((a + b) / 2 + Fraction(1, 997), Fraction(0))
    if kind == "upper":
        return (_frac(rng, -2, 2), abs(_frac(rng, 0, 2)) + Fraction(1, 7))
    return (_frac(rng, -3, 3), _frac(rng, -3, 3))


class CondEval:
    """Evaluates an Assumptions tree at a point with mpmath (None when it
    can't decide)."""

    def __init__(self, point):
        import mpmath

        self.mp = mpmath
        self.env = {
            k: mpmath.mpc(float(re), float(im)) for k, (re, im) in point.items()
        }
        self.exact = point

    def truth(self, n):
        h = getattr(n.func, "id", "") if isinstance(n, ast.Call) else ""
        a = n.args if isinstance(n, ast.Call) else []
        if h == "And":
            vals = [self.truth(x) for x in a]
            return False if False in vals else (None if None in vals else True)
        if h == "Or":
            vals = [self.truth(x) for x in a]
            return True if True in vals else (None if None in vals else False)
        if h == "Not":
            v = self.truth(a[0])
            return None if v is None else not v
        if h in ("Element", "NotElement"):
            v = self.member(a[0], a[1])
            return v if v is None or h == "Element" else not v
        if h in ("Equal", "NotEqual", "Less", "LessEqual", "Greater", "GreaterEqual"):
            vals = [self.value(x) for x in a]
            if None in vals:
                return None
            ok = True
            for x, y in itertools.pairwise(vals):
                if h in ("Equal", "NotEqual"):
                    eq = abs(x - y) < 1e-12
                    ok = ok and (eq if h == "Equal" else not eq)
                    continue
                if abs(x.imag) > 1e-12 or abs(y.imag) > 1e-12:
                    return None
                x, y = x.real, y.real
                ok = ok and {"Less": x < y, "LessEqual": x <= y,
                             "Greater": x > y, "GreaterEqual": x >= y}[h]  # fmt: skip
            return ok
        return None

    def member(self, xn, s):
        x = self.value(xn)
        if x is None:
            return None
        isreal = abs(x.imag) < 1e-12
        isint = isreal and abs(x.real - round(float(x.real))) < 1e-12
        if isinstance(s, ast.Name):
            return {
                "CC": True, "RR": isreal, "ZZ": isint, "QQ": None if isreal else False,
                "HH": x.imag > 0,
            }.get(s.id)  # fmt: skip
        if not isinstance(s, ast.Call):
            return None
        h, a = getattr(s.func, "id", ""), s.args
        if h == "Set":
            vals = [self.value(v) for v in a]
            if None in vals:
                return None
            return any(abs(x - v) < 1e-12 for v in vals)
        if h == "SetMinus":
            p, q = self.member(xn, a[0]), self.member(xn, a[1])
            return None if p is None or q is None else p and not q
        if h == "Union":
            vals = [self.member(xn, v) for v in a]
            return True if True in vals else (None if None in vals else False)
        if h in ("ZZGreaterEqual", "ZZLessEqual"):
            b = self.value(a[0])
            if b is None:
                return None
            return isint and (
                x.real >= b.real if h == "ZZGreaterEqual" else x.real <= b.real
            )
        if h == "ZZBetween":
            lo, hi = self.value(a[0]), self.value(a[1])
            return (
                None
                if lo is None or hi is None
                else isint and lo.real <= x.real <= hi.real
            )
        if h.endswith("Interval"):
            lo, hi = self.value(a[0]), self.value(a[1])
            if lo is None or hi is None or not isreal:
                return False if not isreal else None
            lc = h.startswith("Closed")
            rc = h in ("ClosedInterval", "OpenClosedInterval")
            okl = x.real >= lo.real if lc else x.real > lo.real
            okr = x.real <= hi.real if rc else x.real < hi.real
            return okl and okr
        return None

    def value(self, n):
        mp = self.mp
        if isinstance(n, ast.Name):
            if n.id in self.env:
                return self.env[n.id]
            return {"Pi": mp.mpc(mp.pi), "Infinity": mp.mpc(mp.inf), "ConstI": mp.mpc(1j),
                    "ConstE": mp.mpc(mp.e)}.get(n.id)  # fmt: skip
        if isinstance(n, ast.Constant) and isinstance(n.value, int):
            return mp.mpc(n.value)
        try:
            if isinstance(n, ast.UnaryOp) and isinstance(n.op, ast.USub):
                v = self.value(n.operand)
                return None if v is None else -v
            if isinstance(n, ast.BinOp):
                x, y = self.value(n.left), self.value(n.right)
                if x is None or y is None:
                    return None
                return {ast.Add: lambda: x + y, ast.Sub: lambda: x - y,
                        ast.Mult: lambda: x * y, ast.Div: lambda: x / y,
                        ast.Pow: lambda: x**y}.get(type(n.op), lambda: None)()  # fmt: skip
            if isinstance(n, ast.Call):
                h = getattr(n.func, "id", "")
                vals = [self.value(x) for x in n.args]
                if None in vals:
                    return None
                f = {"Div": lambda a, b: a / b, "Re": lambda a: mp.mpc(a.real),
                     "Im": lambda a: mp.mpc(a.imag), "Abs": lambda a: mp.mpc(abs(a)),
                     "Sqrt": mp.sqrt, "Exp": mp.exp, "Log": mp.log, "Pow": lambda a, b: a**b,
                     "Arg": lambda a: mp.mpc(mp.arg(a)), "Sin": mp.sin, "Cos": mp.cos,
                     "Gamma": mp.gamma}.get(h)  # fmt: skip
                return mp.mpc(f(*vals)) if f else None
        except (ZeroDivisionError, ValueError, OverflowError):
            return None
        return None


def points_for(variables, cond, seed, n=3):
    """``n`` points satisfying ``cond``; [] when none are found."""
    conds = _conjuncts(cond) if cond is not None else []
    doms = {v: base_domain(v, conds) for v in variables}
    rng = random.Random(f"fungrim:{seed}")
    out = []
    for _ in range(200):
        if len(out) >= n:
            break
        pt = {v: sample(d, rng) for v, d in doms.items()}
        if cond is not None and CondEval(pt).truth(cond) is not True:
            continue
        if pt not in out:
            out.append(pt)
    return out, doms


def assumptions_for(dom):
    kind, lo, hi = dom
    if kind == "integer":
        if lo is not None and lo >= 1:
            return {"integer": True, "positive": True}
        if lo is not None and lo >= 0:
            return {"integer": True, "nonnegative": True}
        return {"integer": True}
    if kind == "real":
        if lo is not None and lo >= 0:
            return {"positive": True}
        if hi is not None and hi <= 0:
            return {"negative": True}
        return {"real": True}
    return {}


def _fmt_point(pt):
    return {k: _fmt_complex(re, im) for k, (re, im) in pt.items()}


def _fmt_complex(re, im):
    def q(f):
        return f"Rational({f.numerator}, {f.denominator})"

    return q(re) if not im else f"({q(re)} + I*{q(im)})"


def entries(path: Path):
    """(id, formula Call, variables, assumptions) per make_entry with a Formula."""
    tree = ast.parse(path.read_text(encoding="utf-8"))
    for node in ast.walk(tree):
        if not (
            isinstance(node, ast.Call) and getattr(node.func, "id", "") == "make_entry"
        ):
            continue
        eid, formula, variables, assume = None, None, [], None
        for a in node.args:
            if not (isinstance(a, ast.Call) and isinstance(a.func, ast.Name)):
                continue
            h = a.func.id
            if h == "ID" and a.args and isinstance(a.args[0], ast.Constant):
                eid = a.args[0].value
            elif h == "Formula" and a.args:
                formula = a.args[0]
            elif h == "Variables":
                variables = [x.id for x in a.args if isinstance(x, ast.Name)]
            elif h == "Assumptions" and a.args:
                assume = a.args[0]
        if eid and formula is not None:
            yield eid, formula, variables, assume, node.lineno


def convert(root: Path):
    problems = []
    stats = {"files": 0, "tests_seen": 0, "converted": 0, "skipped": []}
    for path in sorted((root / "pygrim" / "formulas").glob("*.py")):
        stats["files"] += 1
        for eid, formula, variables, assume, line in entries(path):
            if not (
                isinstance(formula, ast.Call)
                and getattr(formula.func, "id", "") == "Equal"
            ):
                continue
            stats["tests_seen"] += 1
            raw = ast.unparse(formula)
            try:
                if "Infinity" in raw:
                    raise Unconvertible("infinity")
                c = Conv(variables)
                sides = [c.code(a) for a in formula.args]
                if len(sides) < 2:
                    raise Unconvertible("Equal arity")
                pts, doms = (
                    points_for(sorted(c.symbols), assume, eid)
                    if c.symbols
                    else ([{}], {})
                )
                if not pts:
                    raise Unconvertible("no sample point satisfies the assumptions")
                syms = {s: assumptions_for(doms[s]) for s in sorted(c.symbols)}
                for k, rhs in enumerate(sides[1:]):
                    p = make("fungrim", path.name, line, "identity",
                             f"{eid}: {raw}", syms, lhs=sides[0], rhs=rhs,
                             points=[_fmt_point(pt) for pt in pts],
                             conditions=ast.unparse(assume) if assume is not None else "",
                             fungrim_id=eid)  # fmt: skip
                    if k:
                        p["id"] += f"#{k}"
                    problems.append(p)
                stats["converted"] += 1
            except Unconvertible as exc:
                stats["skipped"].append((path.name, line, eid, str(exc)))
    return problems, stats
