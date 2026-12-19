"""Seeded analytic, Laurent, directional and asymptotic cases."""

from dataclasses import dataclass
from random import Random


@dataclass(frozen=True)
class Case:
    op: str
    family: str
    source: str
    at: str = "0"
    side: str = "+"
    n: int = 4
    expected: str = ""
    shift: int = 0

    def inputs(self, m):
        x = (
            m.Symbol("x", integer=True, positive=True)
            if self.op == "limit_seq"
            else m.Symbol("x")
        )
        scope = {
            k: getattr(m, k)
            for k in (
                "Rational",
                "S",
                "I",
                "pi",
                "oo",
                "EulerGamma",
                "exp",
                "sin",
                "cos",
                "sinh",
                "log",
                "sqrt",
                "Abs",
                "gamma",
                "erf",
                "Ei",
                "li",
                "besselj",
                "polylog",
                "zeta",
                "Order",
            )
        }
        scope["x"] = x

        def read(text):
            return eval(text, scope)  # generator expressions or a trusted replay file

        return x, read(self.source), read(self.at), read

    def produce(self, m):
        x, f, at, _ = self.inputs(m)
        if self.op == "series":
            return f.series(x, at, self.n, dir=self.side)
        if self.op == "nseries":
            return f.nseries(x, at, self.n, dir=self.side)
        if self.op == "lseries":
            from itertools import islice

            return list(islice(f.lseries(x, at, dir=self.side), self.n))
        if self.op == "residue":
            return m.residue(f, x, at)
        if self.op == "limit_seq":
            return m.limit_seq(f, x)
        if self.op == "limit":
            return m.limit(f, x, at, dir=self.side)
        if self.op == "order":
            return f
        raise ValueError(self.op)


def controls():
    yield Case("series", "li-pole", "li(1+x)", side="-", n=4)
    yield Case("series", "analytic", "li(2+x)", n=4)
    yield Case(
        "limit", "li-limit", "log(x)*(log(x)*li(x)/x - 1)", "oo", "-", expected="1"
    )


def generate(seed=9917, repeats=8):
    r = Random(seed)
    for i in range(repeats):
        a, b, c = r.sample(range(1, 9), 3)
        n = r.randint(2, 7)
        t = f"(x-{a})"
        h = f"(x+{a})"
        for side in ("+", "-"):
            for op in ("series", "nseries", "lseries"):
                for expr in (
                    f"exp({b}*{t})/(1+{c}*{t})",
                    f"sin({t})*log(2+{b}*{t})",
                    f"erf({t}+1)",
                    f"Ei({t}+2)",
                ):
                    yield Case(op, "analytic", expr, str(a), side, n)
                yield Case(
                    op,
                    "laurent",
                    f"exp({b}*{t})/({t}**2*(1+{c}*{t}))",
                    str(a),
                    side,
                    n,
                    shift=2,
                )
                yield Case(op, "directional", f"Abs({t})*exp({b}*{t})", str(a), side, n)
                yield Case(
                    op, "directional", f"sqrt({t}**2)/(1+{c}*{t})", str(a), side, n
                )
            yield Case("series", "li-pole", "li(1+x)", side=side, n=n)
            yield Case(
                "series",
                "at-infinity",
                f"exp({b}/x)/(1+{c}/x)",
                "oo" if side == "-" else "-oo",
                side,
                n,
            )
        for expr, pole in (
            (f"exp({b}*{t})/({t}**3*(1+{c}*{t}))", 3),
            (f"(sin({t})+cos({t}))/{t}**4", 4),
            (f"1/({t}**2*({h}))", 2),
        ):
            yield Case("residue", "laurent", expr, str(a), shift=pole)
        yield Case(
            "order",
            "order",
            f"Order({t}**{n},(x,{a}))*Order({t}**{b},(x,{a}))",
            str(a),
            n=n + b,
        )
        yield Case(
            "order",
            "order",
            f"Order(x**(-{n}),(x,oo))+Order(x**(-{n + b}),(x,oo))",
            "oo",
            "-",
            n,
        )
        yield Case(
            "order",
            "order",
            f"Order(x**(-{n}),(x,oo))*Order(x**(-{b}),(x,oo))",
            "oo",
            "-",
            n + b,
        )
        for source, expected in (
            (f"({a}*x**2+(-1)**x)/(x**2+{b})", str(a)),
            (f"x*sin({b}/x)", str(b)),
            (f"(1+Rational({b},1)/x)**x", f"exp({b})"),
            (f"exp(-x)+{a}", str(a)),
        ):
            yield Case("limit_seq", "sequence", source, "oo", "-", expected=expected)
        # Factoring out the dominant growth exposes a polynomial-scale tail.
        for family, expr in (
            ("gamma", f"gamma(x+{i % 4 + 1})/(gamma(x)*x**{i % 4 + 1})"),
            ("erf", f"erf({b}*x)"),
            ("Ei", "x*exp(-x)*Ei(x)"),
            ("li", "x*exp(-x)*li(exp(x))"),
            ("besselj", f"sqrt(pi*x/2)*besselj(Rational({2 * (i % 3) + 1},2),x)"),
            ("polylog", f"polylog(-{i % 3},-{b}*x)"),
            ("zeta", f"zeta({b}+x)"),
        ):
            yield Case("series", family, expr, "oo", "-", n)
        for family, expr in (
            ("gamma-raw", "gamma(x)"),
            ("Ei-raw", "Ei(x)"),
            ("li-raw", "li(x)"),
            ("besselj-raw", "besselj(Rational(1,2),x)"),
            ("polylog-raw", "polylog(2,-x)"),
            ("zeta-raw", "zeta(x)"),
        ):
            yield Case("series", family, expr, "oo", "-", n)
