"""Small exact families with independently decidable certificates."""

from dataclasses import dataclass
from random import Random

OPS = [
    "rec:init",
    "rec:poly",
    "rec:poly_inconsistent",
    "rec:ratio",
    "rec:roots",
    "rec:repeated",
    "rec:factorial",
    "rec:forcing",
    "pde:transport",
    "pde:separable",
    "pde:check",
    "pde:check_bad",
    "set:union",
    "set:intersection",
    "set:complement",
    "set:xor",
    "set:measure",
    "set:boundary",
    "set:closure",
    "set:finite",
    "set:image_z",
    "set:image_r",
    "set:condition",
    "set:range",
    "set:complex",
    "set:subset",
    "set:solveset",
    "set:solveset_linear",
]


@dataclass(frozen=True)
class Case:
    op: str
    args: list

    def produce(self, m):
        group, op = self.op.split(":")
        a, b, c, d = map(m.Integer, self.args)
        n, x, y = m.symbols("n x y")
        if group == "rec":
            f = m.Function("f")
            if op == "init":
                return m.rsolve(
                    f(n + 2) - (a + b) * f(n + 1) + a * b * f(n), f(n), [c, d]
                )
            if op == "poly":
                return m.rsolve_poly([-1, 1], 2 * a * n + a + b, n)
            if op == "poly_inconsistent":
                return m.rsolve_poly([-1, n + 1], a * n**2, n)
            if op == "ratio":
                return m.rsolve_ratio([-(n + a), n + a + 2], 0, n)
            data = {
                "roots": ([a * b, -(a + b), 1], 0),
                "repeated": ([a * a, -2 * a, 1], 0),
                "factorial": ([-(n + a), 1], 0),
                "forcing": ([-a, 1], (b - a) * b**n),
            }
            return m.rsolve_hyper(*data[op], n)
        if group == "pde":
            u = m.Function("u")(x, y)
            if op == "separable":
                return m.pdsolve(u.diff(x) + a * u.diff(y) + (b * x + c * y) * u, u)
            eq = u.diff(x) + a * u.diff(y) + b * u
            if op == "transport":
                return m.pdsolve(eq, u)
            rhs = m.exp(-b * x) * (y - a * x) ** 2 + (1 if op == "check_bad" else 0)
            verdict, residual = m.checkpdesol(eq, m.Eq(u, rhs), u)
            return m.Tuple(m.true if verdict else m.false, residual)
        left = m.Interval(a, a + 4, left_open=bool(c % 2), right_open=bool(d % 2))
        right = m.Interval(
            a + b, a + b + 4, left_open=bool(d % 2), right_open=bool(c % 2)
        )
        if op == "measure":
            return m.Union(left, right).measure
        if op == "subset":
            result = left.is_subset(m.Interval(a, a + 4, left_open=True))
            return (
                m.true
                if result is True
                else m.false
                if result is False
                else m.Symbol("unknown")
            )
        z = m.Symbol("z", real=True)
        if op == "finite":
            obj = m.Complement(m.FiniteSet(z, a, b), m.FiniteSet(b))
            return m.Tuple(
                *(
                    obj.subs(z, k).contains(j)
                    for k in (a, b, b + 1)
                    for j in (a, b, b + 1)
                )
            )
        objects = {
            "union": lambda: m.Union(left, right),
            "intersection": lambda: m.Intersection(left, right),
            "complement": lambda: m.Complement(left, right),
            "xor": lambda: m.SymmetricDifference(left, right),
            "boundary": lambda: m.Union(left, right).boundary,
            "closure": lambda: m.Union(left, right).closure,
            "image_z": lambda: m.imageset(z, b * z + a, m.S.Integers),
            "image_r": lambda: m.imageset(z, b * z + a, m.S.Reals),
            "condition": lambda: m.ConditionSet(z, z * z < a * a, m.S.Integers),
            "range": lambda: m.Range(a, a + 4 * b, b),
            "complex": lambda: m.ComplexRegion(left * m.Interval(0, b)),
            "solveset": lambda: m.Complement(
                m.solveset((z - a) * (z - b), z, domain=left), m.FiniteSet(b)
            ),
            "solveset_linear": lambda: m.Intersection(
                m.solveset(z < b, z, domain=m.S.Reals), left
            ),
        }
        obj = objects[op]()
        answer = []
        for real, imag in probes(self):
            v = m.Rational(real, 2) + m.I * m.Rational(imag, 2)
            result = m.Contains(v, obj) if op != "complex" else obj.contains(v)
            answer.append(result)
        return m.Tuple(*answer)


def probes(case):
    a, b, _, _ = case.args
    rr = range(
        min(-2 * a, 2 * b, 2 * a) - 2, max(2 * (a + b + 4), 2 * (a + 4 * b), 2 * b) + 3
    )
    if case.op == "set:complex":
        return [
            (r, i)
            for r in range(2 * a - 1, 2 * a + 10)
            for i in (-1, 0, 1, 2 * b, 2 * b + 1)
        ]
    return [(r, 0) for r in rr] + [(2 * a, 2)]


def generate(seed, repeats):
    rand = Random(seed)
    for i in range(repeats):
        a = rand.randint(2, 6)
        for op in OPS:
            b = rand.choice([k for k in range(1, 7) if k != a])
            yield Case(op, [a, b, i % 4, (i // 2) % 4])


def controls():
    return generate(8830, 1)
