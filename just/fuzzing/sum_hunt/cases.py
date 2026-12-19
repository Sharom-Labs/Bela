"""Bounded summation descriptors; the family supplies analytic tail hypotheses."""

from dataclasses import dataclass
from random import Random


@dataclass(frozen=True)
class Case:
    op: str
    family: str
    a: int = 1
    p: int = 2
    c: int = 1
    b: int | None = None

    def problem(self, m):
        k, n = m.symbols("k n", integer=True)
        a, p, c = map(m.Integer, (self.a, self.p, self.c))
        q = m.Rational(1, p)
        f = {
            "poly": lambda: c * k**p + k,
            "harmonic": lambda: c / k**p,
            "alternate": lambda: c * (-1) ** k / k**p,
            "geometric": lambda: c * q**k,
            "hyper": lambda: c * m.binomial(2 * k, k) * m.Rational(1, 8) ** k,
            "factorial": lambda: c / m.factorial(k),
            "rational": lambda: c / m.prod(k + j for j in range(int(p))),
            "ratio": lambda: (k + c + 1) / (k + c),
            "productpoly": lambda: c * (k + p),
            "productgeom": lambda: q**k,
            "wallis": lambda: (2 * k) ** 2 / ((2 * k - 1) * (2 * k + 1)),
            "producttail": lambda: 1 + q**k,
            "productzero": lambda: 1 - 1 / k**2,
            "bilateral": lambda: m.Symbol("x", positive=True) ** k,
            "delta": lambda: c + m.KroneckerDelta(m.Symbol("x"), 2),
            "zero": lambda: m.S.Zero,
            "oscillate": lambda: (1 + m.cos(m.pi * k)) / 2,
            "piecewise": lambda: m.Piecewise((0, m.Eq(m.Mod(k, 2), 0)), (1 / k, True)),
            "pole": lambda: 1 / (k - c) ** p,
        }[self.family]()
        finite = self.op in ("sum", "sumdo", "prod", "proddo", "delta")
        return (
            f,
            k,
            (-m.oo if self.family == "bilateral" else a),
            (m.Integer(self.b) if self.b is not None else n if finite else m.oo),
        )

    def produce(self, m):
        from importlib import import_module

        f, k, a, b = self.problem(m)
        lim = (k, a, b)
        if self.op == "delta":
            return import_module(m.__name__ + ".concrete.delta").deltaproduct(f, lim)
        if self.op == "residue":
            return import_module(m.__name__ + ".concrete.summations").eval_sum_residue(
                f, lim
            )
        if self.op == "pconv":
            return m.Product(f, lim).is_convergent()
        if self.op == "conv":
            return m.Sum(f, lim).is_convergent()
        if self.op == "abs":
            return m.Sum(f, lim).is_absolutely_convergent()
        if self.op in ("sum", "inf"):
            return m.summation(f, lim)
        if self.op in ("prod", "infprod"):
            return m.product(f, lim)
        return (m.Product if self.op in ("proddo", "infproddo") else m.Sum)(
            f, lim
        ).doit()


def controls():
    return [
        Case("residue", "zero"),
        Case("inf", "bilateral"),
        Case("inf", "rational", 1, 10, 2),
        Case("delta", "delta", 1, 2, 1, 3),
        Case("conv", "piecewise"),
        Case("pconv", "productzero"),
        Case("infprod", "productzero"),
    ]


def generate(seed, size, hard):
    r = Random(seed)
    ops = (
        "sum",
        "sumdo",
        "prod",
        "proddo",
        "inf",
        "infdo",
        "infprod",
        "infproddo",
        "conv",
        "abs",
        "pconv",
    )
    for i in range(size):
        op = ops[i % len(ops)]
        a = r.randint(1, 6)
        p = r.randint(2, 6)
        c = r.randint(1, 8)
        if hard and i % 13 == 0:
            yield Case("residue", "zero", a, p, c)
            continue
        if hard and i % 13 == 1:
            yield Case("delta", "delta", a, p, c, a + r.randint(1, 5))
            continue
        if hard and i % 13 == 2:
            yield Case(r.choice(("inf", "infdo")), "rational", a, r.randint(4, 14), c)
            continue
        if hard and i % 13 == 3:
            yield Case(r.choice(("inf", "infdo")), "bilateral")
            continue
        families = {
            "sum": ("poly", "harmonic", "geometric", "rational", "factorial"),
            "sumdo": (
                "poly",
                "harmonic",
                "geometric",
                "rational",
                "hyper",
                "factorial",
            ),
            "prod": ("ratio", "productpoly", "productgeom"),
            "proddo": ("ratio", "productpoly", "productgeom"),
            "inf": (
                "geometric",
                "rational",
                "harmonic",
                "alternate",
                "hyper",
                "factorial",
                "oscillate",
            ),
            "infdo": (
                "geometric",
                "rational",
                "harmonic",
                "alternate",
                "hyper",
                "factorial",
                "oscillate",
            ),
            "infprod": ("wallis", "producttail", "productzero", "productgeom"),
            "infproddo": ("wallis", "producttail", "productzero", "productgeom"),
            "conv": (
                "harmonic",
                "alternate",
                "oscillate",
                "piecewise",
                "pole",
                "rational",
                "hyper",
            ),
            "abs": (
                "harmonic",
                "alternate",
                "oscillate",
                "piecewise",
                "pole",
                "rational",
                "factorial",
            ),
            "pconv": ("wallis", "producttail", "productzero", "productgeom", "ratio"),
        }[op]
        family = r.choice(families)
        if (
            family in ("harmonic", "alternate")
            and op not in ("sum", "sumdo")
            and i % 3 == 0
        ):
            p = 1
        yield Case(op, family, a, p, c)
