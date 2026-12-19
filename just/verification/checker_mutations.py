"""Deterministic adversarial fixtures with independently known correct answers.

No producer is called to construct an answer. Each mutation has an analytic
witness (or a missing required member/domain point), irrespective of what the
checker knows. The gate runs the full grid; pytest samples every kind.
"""

from collections import Counter
from dataclasses import dataclass

from just.fuzzing._fuzz_result_check import check

VERIFIED = {"proven-by-exact-check", "certified-at-points"}
FULL = 50


@dataclass(frozen=True)
class Fixture:
    op: str
    args: list
    correct: object
    mutants: dict
    kw: dict | None = None

    def capture(self, value):
        if isinstance(value, Exception):
            return ("python-error", self.op, self.args, self.kw or {}, value)
        return ("python", self.op, self.args, self.kw or {}, value)


def fixtures(m, i):
    from sympy_bela.sympy.matrices.exceptions import NonInvertibleMatrixError

    x = m.Symbol("x", real=True)
    a, b, c = map(m.Integer, (i + 2, i + 3, i + 4))
    f, g = x - a, x - b
    yield (
        "solve",
        Fixture(
            "solve",
            [f * g, x],
            [a, b],
            {
                "drop-solution": [a],
                "replace-solution": [a, c],
                "flip-sign": [-a, b],
                "duplicate-solution": [a, a, b],
            },
        ),
    )
    # Same-named symbols with different assumptions are distinct inputs.
    p = m.Symbol("p", positive=True)
    yield (
        "solve",
        Fixture(
            "solve",
            [f * p, x],
            [a],
            {"wrong-assumption": [m.Symbol("p", negative=True)]},
        ),
    )
    matrix = m.Matrix([[1, a], [0, 1]])
    inverse = m.Matrix([[1, -a], [0, 1]])
    yield (
        "MatrixBase.inv",
        Fixture(
            "MatrixBase.inv",
            [matrix],
            inverse,
            {
                "entry-perturbation": inverse + m.Matrix([[0, 1], [0, 0]]),
                "flip-sign": -inverse,
                "transpose": inverse.T,
                "false-singularity": NonInvertibleMatrixError("singular"),
            },
        ),
    )
    ident = m.eye(2)
    yield (
        "MatrixBase.rref",
        Fixture(
            "MatrixBase.rref",
            [matrix],
            (ident, (0, 1)),
            {
                "entry-perturbation": (matrix, (0, 1)),
                "drop-pivot": (ident, (0,)),
                "flip-sign": (-ident, (0, 1)),
                "reorder-pivots": (ident, (1, 0)),
            },
        ),
    )
    primitive = a * x * x
    bump = m.Piecewise((x, x > c + 20), (0, True))
    yield (
        "integrate",
        Fixture(
            "integrate",
            [2 * a * x, x],
            primitive,
            {
                "flip-sign": -primitive,
                "slope-error": primitive + x,
                "missed-interval": primitive + bump,
            },
        ),
    )
    yield (
        "integrate",
        Fixture(
            "integrate",
            [a / x, x],
            a * m.log(m.Abs(x)),
            {
                "wrong-branch": a * m.log(x),
                "wrong-branch-negative": a * m.log(-x),
            },
        ),
    )
    t = x
    x = m.Symbol("x")
    primitive = a * x * x
    bump = m.Piecewise((x, x > c + 20), (0, True))

    u = m.Function("u")(x)
    C = m.Symbol("C1")
    ode = u.diff(x) - 2 * a * x
    rhs = primitive + C
    yield (
        "dsolve",
        Fixture(
            "dsolve",
            [ode, u],
            m.Eq(u, rhs),
            {
                "flip-sign": m.Eq(u, -rhs),
                "slope-error": m.Eq(u, rhs + x),
                "missed-interval": m.Eq(u, rhs + bump),
                "drop-integration-constant": m.Eq(u, primitive),
            },
        ),
    )
    # This branch lies beyond all the native residual sampling points.
    local = m.Piecewise((2 * a * x, x < c + 20), (2 * a * x + 1, True))
    piece = primitive + m.Piecewise((0, x < c + 20), (x - c - 20, True))
    yield (
        "dsolve",
        Fixture(
            "dsolve",
            [u.diff(x) - local, u],
            m.Eq(u, piece + C),
            {
                "drop-piecewise-case": m.Eq(u, rhs),
            },
        ),
    )
    x = t

    split = a / f + b / g
    combined = (a * g + b * f) / (f * g)
    hole = m.Mul(x - c, m.Pow(x - c, -1, evaluate=False), evaluate=False)
    for op, src, dst in [
        ("apart", combined, split),
        ("together", split, combined),
        ("cancel", combined, combined),
    ]:
        yield (
            op,
            Fixture(
                op,
                [src],
                dst,
                {
                    "flip-sign": -dst,
                    "coefficient-error": dst + 1 / f,
                    "drop-term": a / f,
                    "introduced-pole": m.Mul(dst, hole, evaluate=False),
                },
            ),
        )
    trig = a * (m.sin(x) ** 2 + m.cos(x) ** 2) + b
    yield (
        "trigsimp",
        Fixture(
            "trigsimp",
            [trig],
            a + b,
            {
                "flip-sign": -a - b,
                "coefficient-error": a + b + 1,
                "drop-term": b,
                "introduced-pole": m.Mul(
                    a + b,
                    m.tan(x),
                    m.cos(x),
                    m.Pow(m.sin(x), -1, evaluate=False),
                    evaluate=False,
                ),
            },
        ),
    )
    yield (
        "roots",
        Fixture(
            "roots",
            [f**2 * g, x],
            {a: 2, b: 1},
            {
                "drop-multiplicity": {a: 1, b: 1},
                "add-multiplicity": {a: 2, b: 2},
                "drop-root": {a: 2},
                "wrong-root": {a: 2, c: 1},
            },
        ),
    )
    poly = lambda e: m.Poly(e, x, domain="ZZ")
    yield (
        "Poly.gcd",
        Fixture(
            "Poly.gcd",
            [poly(2 * a * f * f), poly(4 * a * f * g)],
            poly(2 * a * f),
            {
                "remove-content": poly(f),
                "drop-factor": poly(2 * a),
                "flip-sign": poly(-2 * a * f),
                "wrong-domain": m.Poly(2 * a * f, x, domain="QQ"),
            },
        ),
    )
    other = x - (b + a)
    res = a - (b + a)
    yield (
        "Poly.resultant",
        Fixture(
            "Poly.resultant",
            [poly(f), poly(other)],
            res,
            {
                "flip-sign": -res,
                "off-by-one": res + 1,
                "spurious-common-root": m.S.Zero,
                "drop-factor": m.S.NegativeOne,
            },
        ),
    )
    q = m.Symbol("q", positive=True)
    logsum, logprod = a * m.log(p) + m.log(q), m.log(p**a * q)
    # The bounded Python real sampler's complete coordinate alphabet.
    nodal = m.prod(p - t for t in (0, 1, -1, 2, -2, 4, -4, m.S.Half, -m.S.Half))
    for op, src, dst in [
        ("expand_log", logprod, logsum),
        ("logcombine", logsum, logprod),
    ]:
        yield (
            op,
            Fixture(
                op,
                [src],
                dst,
                {
                    "flip-sign": -dst,
                    "off-by-one": dst + 1,
                    "wrong-branch": a * m.log(-p) + m.log(q)
                    if op == "expand_log"
                    else m.log(-(p**a) * q),
                    "matches-sample-grid": dst + nodal,
                    "wrong-assumption": dst.xreplace({p: m.Symbol("p", real=True)}),
                },
            ),
        )
    source = m.sqrt(p) * m.sqrt(q)
    merged = m.sqrt(p * q)
    root_scale = a * merged
    yield (
        "powsimp",
        Fixture(
            "powsimp",
            [a * source],
            root_scale,
            {
                "flip-sign": -root_scale,
                "exponent-error": a * (p * q) ** m.Rational(3, 2),
                "matches-sample-grid": root_scale + nodal,
                "wrong-branch": a * m.sqrt(-p * q),
                "wrong-assumption": root_scale.xreplace({p: m.Symbol("p", real=True)}),
            },
        ),
    )
    # Rational conversion of the exact displayed decimal a.125.
    converted = a + m.Rational(1, 8)
    y = m.Symbol("y", positive=True)
    src = m.Float(f"{a}.125") + m.log(y)
    dst = converted + m.log(y)
    hidden = m.Piecewise((1, y > c + 20), (0, True))
    yield (
        "nsimplify",
        Fixture(
            "nsimplify",
            [src],
            dst,
            {
                "flip-sign": -dst,
                "wrong-rounding": dst + m.Rational(1, 100),
                "hidden-branch": dst + hidden,
                "wrong-branch": converted + m.log(-y),
                "matches-ball-tolerance": dst + m.Rational(1, 2**400),
            },
            {"rational": True},
        ),
    )
    # A constant plus linear integrand over reversed and varying rational bounds.
    exact = a * (1 - b * b) / 2 + c * (1 - b)
    yield (
        "integrate-definite",
        Fixture(
            "integrate",
            [a * x + c, (x, b, m.S.One)],
            exact,
            {
                "flip-sign": -exact,
                "off-by-constant": exact + 1,
                "drop-endpoint": a / 2 + c,
                "omit-linear-term": c * (1 - b),
            },
        ),
    )


def audit(m, count, *, start=0):
    results = {}
    controls = {}
    examples = {}
    for i in range(start, start + count):
        for name, fixture in fixtures(m, i):
            kind = check(m, [fixture.capture(fixture.correct)])["kind"]
            controls.setdefault(name, Counter())[kind] += 1
            for mutation, value in fixture.mutants.items():
                assert value != fixture.correct, (name, mutation, i)
                row = check(m, [fixture.capture(value)])
                kind = "wrongly-verified" if row["kind"] in VERIFIED else row["kind"]
                results.setdefault(name, {}).setdefault(mutation, Counter())[kind] += 1
                if kind == "wrongly-verified":
                    examples.setdefault((name, mutation), (i, repr(value)))
    return (
        results,
        controls,
        {f"{op}/{kind}": value for (op, kind), value in examples.items()},
    )


CHECKERS = frozenset(
    {
        "solve",
        "MatrixBase.inv",
        "integrate",
        "dsolve",
        "apart",
        "together",
        "cancel",
        "trigsimp",
        "roots",
        "MatrixBase.rref",
        "Poly.gcd",
        "Poly.resultant",
        "expand_log",
        "logcombine",
        "nsimplify",
        "powsimp",
        "integrate-definite",
    }
)


def failures(results, controls, examples, count):
    if set(results) != CHECKERS or set(controls) != CHECKERS:
        yield "mutation audit checker coverage changed"
    for op, kinds in sorted(results.items()):
        if len(kinds) < 4 or any(
            sum(tally.values()) != count for tally in kinds.values()
        ):
            yield f"{op}: incomplete mutation coverage: {kinds}"
        if not controls[op]["proven-by-exact-check"]:
            yield f"{op}: no correct control proved"
        if controls[op]["refuted"]:
            yield f"{op}: checker refuted a correct control"
        for mutation, tally in kinds.items():
            if set(tally) - {"refuted", "unknown"}:
                yield f"{op}/{mutation}: {dict(tally)}; example: {examples.get(f'{op}/{mutation}')}"
