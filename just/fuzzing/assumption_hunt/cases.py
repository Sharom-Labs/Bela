"""Deterministic controls and branch-stressing grammar (trusted local fixtures)."""

from dataclasses import dataclass
from random import Random


@dataclass(frozen=True)
class Case:
    op: str
    source: str
    fact: str = ""
    domain: str = "real"
    tag: str = ""

    def inputs(self, m, *, oracle=False):
        facts = {} if oracle or self.op in ("ask", "refine") else {self.domain: True}
        x = m.Symbol("x", **facts)
        ns = {
            name: getattr(m, name)
            for name in (
                "Abs",
                "sign",
                "sqrt",
                "Pow",
                "Mul",
                "Add",
                "log",
                "exp",
                "tanh",
                "asin",
                "acos",
                "coth",
                "sin",
                "cos",
                "Eq",
                "Ne",
                "Gt",
                "Ge",
                "Lt",
                "Le",
                "And",
                "Or",
                "Xor",
                "Piecewise",
                "Interval",
                "Union",
                "FiniteSet",
                "I",
                "oo",
                "pi",
                "Rational",
                "GoldenRatio",
                "true",
                "false",
            )
        }
        value = eval(self.source, ns | {"x": x})
        return x, value

    def produce(self, m):
        x, v = self.inputs(m)
        if self.op == "is":
            return getattr(v, "is_" + self.fact)
        if self.op in ("ask", "refine"):
            assumptions = getattr(m.Q, self.domain)(x)
            if self.op == "ask":
                return m.ask(getattr(m.Q, self.fact)(v), assumptions)
            return m.refine(v, assumptions)
        if self.op == "univariate":
            return m.solve_univariate_inequality(v, x, relational=False)
        if self.op == "reduce":
            return m.reduce_inequalities(v, x)
        if self.op == "solveset":
            return m.solveset(v, x, domain=m.S.Reals)
        if self.op == "xor":
            return m.simplify(v)
        return {
            "union": lambda: m.Union(*v),
            "intersect": lambda: m.Intersection(*v),
            "difference": lambda: m.Complement(*v),
        }[self.op]()


def controls():
    yield Case("is", "oo + 1/sqrt(x)", "extended_positive", "negative", "infinite-sign")
    yield Case(
        "is", "-oo + 1/sqrt(x)", "extended_negative", "negative", "infinite-sign"
    )
    yield Case("is", "asin(coth(8))", "extended_real", tag="coth-cut")
    yield Case("is", "log(x,evaluate=False)", "finite", "integer", "log-zero")
    yield Case("is", "log(x,evaluate=False)", "finite", "nonnegative", "log-zero")
    yield Case(
        "ask",
        "Pow(x,Rational(1,2),evaluate=False)",
        "nonzero",
        "nonzero",
        "nonzero-power",
    )
    yield Case(
        "xor",
        "Xor(Ge(x,0,evaluate=False),true,Gt(x,-1,evaluate=False),evaluate=False)",
        tag="xor-endpoint",
    )


FACTS = (
    "positive",
    "negative",
    "zero",
    "real",
    "integer",
    "finite",
    "nonzero",
    "rational",
    "nonnegative",
    "nonpositive",
)
DOMAINS = (
    "real",
    "positive",
    "negative",
    "nonzero",
    "nonnegative",
    "integer",
    "rational",
    "imaginary",
    "zero",
)


def generate(seed, size, hard):
    r = Random(seed)
    for i in range(size):
        a, b, d = r.sample(range(-8, 9), 3)
        k = r.randint(2, 9)
        mode = i % 20
        op = ("is", "ask")[i % 2]
        domain = r.choice(DOMAINS)
        fact = r.choice(FACTS)
        if hard and mode < 5:
            if mode == 0:
                sign = r.choice(("", "-"))
                yield Case(
                    "is",
                    f"{sign}oo + {k}/sqrt(x)",
                    "extended_" + ("negative" if sign else "positive"),
                    "negative",
                    "infinite-sign",
                )
            elif mode == 1:
                yield Case(
                    "is",
                    f"{r.choice(('asin', 'acos'))}(coth({r.choice((-1, 1)) * r.randint(6, 25)}))",
                    "extended_real",
                    tag="coth-cut",
                )
            elif mode == 2:
                yield Case(
                    "is",
                    f"log({k}*x,evaluate=False)",
                    "finite",
                    r.choice(("integer", "nonnegative", "real")),
                    "log-zero",
                )
            elif mode == 3:
                yield Case(
                    "ask",
                    f"Pow(x,Rational(1,{r.choice((2, 4, 6, 8))}),evaluate=False)",
                    "nonzero",
                    "nonzero",
                    "nonzero-power",
                )
            else:
                lo, hi = sorted((a, b))
                yield Case(
                    "xor",
                    f"Xor(Ge(x,{hi},evaluate=False),true,Gt(x,{lo},evaluate=False),evaluate=False)",
                    tag="xor-endpoint",
                )
        elif mode < 7:
            f = r.choice(
                (
                    f"x+({a})",
                    f"{k}*x**2",
                    f"x**{k}",
                    "log(x,evaluate=False)",
                    f"{a}+sqrt({k})",
                    f"exp(x)+({a})",
                    "tanh(x)",
                    "Abs(x)",
                    "Pow(x,-1,evaluate=False)",
                    "Mul(0,x,evaluate=False)",
                    "x",
                )
            )
            yield Case(op, f, fact, domain)
        elif mode < 11:
            f = r.choice(
                (
                    "Abs(x)",
                    "sign(x)",
                    "sqrt(x**2)",
                    f"Piecewise((x+({a}),x<0),({b}-x,True),evaluate=False)",
                    f"Abs(x)**{2 * k}",
                    "Abs(1/x)",
                    "sqrt((x+1)**2)",
                )
            )
            yield Case("refine", f, domain=domain)
        elif mode < 17:
            op = ("univariate", "reduce", "solveset")[(mode - 11) // 2]
            n = r.choice(
                (
                    f"(x-({a}))*(x-({b}))**2",
                    f"(x-({a}))**2-{k}",
                    f"(x-({a}))**3-{k}*(x-({a}))-1",
                    f"(x-({a}))**{k}-{b}",
                )
            )
            # Held factors keep the distinction between a removable hole and a value.
            if hard and i % 3 == 0:
                n = f"Mul({n},Pow(x-({a}),-1,evaluate=False),evaluate=False)"
            elif i % 2 == 0:
                n = f"({n})/(x-({d}))**{r.randint(1, 3)}"
            cmp = r.choice(("Ge", "Gt", "Le", "Lt", "Ne"))
            rel = f"{cmp}({n},0,evaluate=False)"
            if op == "reduce" and i % 2:
                rel = f"[{rel}, Ge(x,{min(a, b)},evaluate=False)]"
            yield Case(op, rel)
        else:
            lo, mid, hi = sorted((a, b, d))
            left = f"Interval({lo},{mid},{r.choice((True, False))},{r.choice((True, False))})"
            right = f"Interval({mid},{hi},{r.choice((True, False))},{r.choice((True, False))})"
            if hard and i % 2:
                left = f"Union({left},FiniteSet({mid},{hi + 1}),evaluate=False)"
            yield Case(
                ("union", "intersect", "difference")[mode - 17], f"({left},{right})"
            )
