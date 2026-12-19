"""Seeded simplifier descriptors and in-domain exact rational complex probes."""

from dataclasses import dataclass
from random import Random


@dataclass(frozen=True)
class Case:
    op: str
    family: str
    source: str
    domain: str = "complex"
    seed: int = 0
    mode: str = ""
    conjugate_point: tuple[int, int] = (2, 4)

    def inputs(self, m):
        assumptions = {
            "complex": {"complex": True},
            "real": {"real": True},
            "positive": {"positive": True},
            "positive-y": {"real": True},
        }[self.domain]
        x = m.Symbol("x", **assumptions)
        y = m.Symbol(
            "y", **({"positive": True} if self.domain == "positive-y" else assumptions)
        )
        env = {
            name: getattr(m, name)
            for name in (
                "Add",
                "Mul",
                "Pow",
                "Rational",
                "Float",
                "sqrt",
                "sin",
                "cos",
                "tan",
                "exp",
                "log",
                "sinh",
                "cosh",
                "atan",
                "Abs",
                "I",
                "pi",
                "oo",
            )
        }
        # Only the built-in descriptor grammar (or a trusted local replay file).
        return (
            x,
            y,
            eval(self.source, env | {"x": x, "y": y}),
        )

    def produce(self, m):
        x, _, e = self.inputs(m)
        opts = {}
        if self.op in ("powsimp", "logcombine", "expand_log", "expand_power_base"):
            opts["force"] = False
        if self.op == "powsimp" and self.mode:
            opts["combine"] = self.mode
        if self.op == "radsimp" and self.mode == "numeric":
            opts["symbolic"] = False
        if self.op == "nsimplify":
            opts["rational"] = True
            if self.mode == "exact":
                opts["rational_conversion"] = "exact"
        if self.op == "apart":
            return e, m.apart(e, x, full=self.mode == "full")
        return e, getattr(m, self.op)(e, **opts)

    def probes(self):
        # Each scalar is (real numerator, imaginary numerator, denominator).
        if self.family == "signed-infinity":
            yield (-1, 0, 1), (1, 0, 1)
            return
        if self.family == "conjugate-zero":
            x, y = self.conjugate_point
            yield (x, 0, 1), (y, 0, 1)
        r = Random(self.seed)
        for _ in range(5):

            def draw(positive):
                real = r.randint(1, 11) if positive else r.randint(-11, 11)
                imag = r.choice((-7, -3, 0, 3, 7)) if self.domain == "complex" else 0
                return real, imag, r.randint(1, 9)

            yield (
                draw(self.domain == "positive"),
                draw(self.domain in ("positive", "positive-y")),
            )
        if self.domain == "complex":
            for n in (18, 38):
                d = 2**n
                for side in (-1, 1):
                    yield (-2 * d, side, d), (-3 * d, side, d)
                    yield (-2 * d, side, d), (-3 * d, -side, d)
            yield (-2, 0, 1), (-3, 0, 1)


def controls():
    yield Case("radsimp", "conjugate-zero", "1/(x+sqrt(y))", "positive-y")
    for mode in ("", "full"):
        for sign in ("", "-"):
            yield Case(
                "apart", "signed-infinity", f"(x+2)*(x+({sign}oo))", "real", mode=mode
            )


def generate(seed=7719, repeats=8):
    r = Random(seed)
    for _ in range(repeats):
        a, b, k = r.sample(range(1, 10), 3)
        p = r.randrange(2**62)
        signed_b = r.choice((-b, b))
        frac = f"(x**2-{a * a})/((x-{a})*(x+{b})**2)"
        mixed = f"1/(x+{a}*y)-{b}/(x-{k}*y)"
        trig = f"sin({a}*x)**2 + cos({a}*x)**2 + 2*sin(y)*cos(y)-sin(2*y)"
        for op, family, src, mode in (
            ("simplify", "trigonometric", trig, ""),
            ("simplify", "exp-log", f"log(exp({a}*x))+log(exp(-{a}*x))", ""),
            ("simplify", "radical", f"sqrt(x**2)*sqrt(y**2)/(x*y)+{a}", ""),
            ("simplify", "rational", frac, ""),
            ("trigsimp", "trigonometric", trig, ""),
            (
                "trigsimp",
                "quotients",
                f"(cos({a}*x)**2-1)/sin({a}*x)**2+sinh(y)**2-cosh(y)**2",
                "",
            ),
            ("trigsimp", "phase", f"sin({a}+x)*cos(y)-cos({a}+x)*sin(y)", ""),
            (
                "powsimp",
                "bases",
                f"Mul(Pow(x,Rational(1,{a + 1}),evaluate=False),Pow(y,Rational(1,{a + 1}),evaluate=False),evaluate=False)",
                "base",
            ),
            (
                "powsimp",
                "exponents",
                f"Mul(x**(y/{a}),x**(-y/{a}+{b}),evaluate=False)",
                "exp",
            ),
            (
                "powsimp",
                "nested",
                f"Pow(Pow(x*y,{a},evaluate=False),Rational(1,{a + 1}),evaluate=False)*y**Rational(1,{a + 1})",
                "",
            ),
            ("logcombine", "sum", f"{a}*log(x)+{a}*log(y)", ""),
            ("logcombine", "imaginary-coefficient", f"I*{a}*log(x) - I*{a}*log(y)", ""),
            (
                "powsimp",
                "opposite-bases",
                f"Mul(x**Rational(1,{a + 1}),(-x)**Rational(1,{a + 1}),evaluate=False)",
                "base",
            ),
            ("expand_log", "square", f"log((-x)**{2 * a},evaluate=False)", ""),
            ("logcombine", "phase", f"log(-x)-{a}*log(-y)", ""),
            ("expand_log", "product", f"log(x*y**{a},evaluate=False)", ""),
            ("expand_log", "nested", f"log(exp({a}*x)*y,evaluate=False)", ""),
            (
                "expand_power_base",
                "product",
                f"Pow(Mul(x,y,evaluate=False),Rational({a},{a + 1}),evaluate=False)",
                "",
            ),
            (
                "expand_power_base",
                "nested",
                f"Pow(Mul(x**{a},y,evaluate=False),Rational(1,{a + 1}),evaluate=False)",
                "",
            ),
            ("radsimp", "conjugate-zero", f"1/({a}*x+({signed_b})*sqrt(y))", ""),
            ("radsimp", "numeric", f"1/({a}+sqrt(2)+{b}*sqrt(3))", ""),
            ("radsimp", "radical", f"1/({a}*x+sqrt(y)+sqrt(2))", "numeric"),
            *(
                (op, "rational", frac, mode)
                for op, mode in (
                    ("cancel", ""),
                    ("ratsimp", ""),
                    ("apart", ""),
                    ("apart", "full"),
                    ("together", ""),
                )
            ),
            *(
                (op, "mixed", mixed, "")
                for op in ("cancel", "ratsimp", "apart", "together")
            ),
            ("nsimplify", "dyadic", f"Float('{a}.125')*x+Float('-{b}.5')", "exact"),
            ("nsimplify", "decimal", f"Float('{a}.1234')*x+Float('-{b}.05')", ""),
            ("nsimplify", "dyadic", f"Float('{a}.125')*x+Float('-{b}.5')", ""),
        ):
            domains = (
                ("complex", "positive")
                if op
                in (
                    "powsimp",
                    "logcombine",
                    "expand_log",
                    "expand_power_base",
                )
                else ("positive-y",)
                if family == "conjugate-zero"
                else ("complex",)
            )
            for domain in domains:
                point = (signed_b, a * a) if family == "conjugate-zero" else (2, 4)
                yield Case(op, family, src, domain, p, mode, point)
