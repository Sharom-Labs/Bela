"""Deterministic wrong-answer witnesses for the ODE replay verdicts."""

from .ode_runner import classify
from .ode_series_check import verify_jet
from .ode_verify import numeric, symbolic

SAMPLE_COUNT = 64
POSITIVE = frozenset({"verified", "checked_jet"})


def cases(k, s):
    """Each control and mutant differ by one independently known obligation."""
    x = s.Symbol("x", real=True)
    yfun = s.Function("y")
    y = yfun(x)
    c1, c2, a = s.symbols("C1 C2 a", real=True)
    k = s.Integer(k)
    eq = lambda rhs: s.Eq(y, rhs)
    dy = y.diff(x)
    linear = c1 + c2 * x + k * x**2
    yield "drop-constant", dy.diff(x) - 2 * k, y, {}, eq(linear), eq(linear - c2 * x)
    yield "flip-sign", dy - k, y, {}, eq(c1 + k * x), eq(c1 - k * x)
    yield "wrong-ivp", dy - k, y, {yfun(0): k}, eq(k + k * x), eq(k + 1 + k * x)
    ode = dy - k * x**2 - 4 * x**3
    exact = c1 + k * x**3 / 3
    jet = eq(exact + s.Order(x**4))
    yield "jet-coefficient", ode, y, {}, jet, eq(exact + x**2 + s.Order(x**4))
    yield "overclaim-order", ode, y, {}, jet, eq(exact + s.Order(x**5))
    yield "drop-jet-constant", ode, y, {}, jet, eq(exact - c1 + s.Order(x**4))
    implicit = s.sqrt(y - x)
    yield (
        "wrong-principal-root",
        dy - 1,
        y,
        {yfun(0): k**2},
        s.Eq(implicit, k),
        s.Eq(implicit, -k),
    )
    # Periodicity changes exp(log(.)) but not the principal logarithm itself.
    log = s.log(y - x)
    yield (
        "wrong-principal-log",
        dy - 1,
        y,
        {yfun(0): k},
        s.Eq(log, s.log(k)),
        s.Eq(log, s.log(k) + 2 * s.pi * s.I),
    )
    p = s.Piecewise((k, s.Eq(a, 0)), (k * s.exp(a * x), True))
    q = s.Piecewise((k * s.exp(a * x), s.Ne(a, 0)))
    yield "drop-piecewise-arm", dy - a * y, y, {yfun(0): k}, eq(p), eq(q)
    # The complete analytic family has the translated parabolas and y=0.
    parabola = eq((x + c1 + k) ** 2 / 4)
    yield "omit-singular-solution", dy**2 - y, y, {}, [parabola, eq(0)], [parabola]

    # Analytic recurrence, not the legacy polynomial-coefficient proof.
    a0, a1 = s.symbols("a0 a1")
    forcing = dy.diff(x) - k * s.exp(x)
    approx = a0 + a1 * x + k * (x**2 / 2 + x**3 / 6 + x**4 / 24)
    data = {yfun(0): a0, s.Subs(dy, x, 0): a1}
    tail = s.O(x**5)
    yield (
        "analytic-jet-coefficient",
        forcing,
        y,
        data,
        eq(approx + tail),
        eq(approx + k * x**3 + tail),
    )
    yield "analytic-jet-ivp", forcing, y, data, eq(approx + tail), eq(approx + k + tail)
    # Two names, but only one degree of freedom after mutation.
    u, v = s.symbols("U V")
    body = approx.xreplace({a0: u, a1: v})
    yield (
        "analytic-jet-rank",
        forcing,
        y,
        {},
        eq(body + tail),
        eq(body - v * x + v + tail),
    )
    yield (
        "analytic-jet-remainder",
        forcing,
        y,
        data,
        eq(approx + tail),
        eq(approx + s.O(x**6)),
    )

    # Polar-scale extension needs an invertible pivot and one free constant
    # for each distinct exponential, not just a small residual.
    ordinary, growing = 1 + tail, (1 + tail) * s.exp(k / x)
    operator = dy.diff(x) + (2 / x + k / x**2) * dy
    u, v = s.symbols("U V")
    good = eq(u * ordinary + v * growing)
    yield (
        "irregular-jet-residual",
        operator,
        y,
        {},
        good,
        eq(u * ordinary + v * (1 + x + tail) * s.exp(k / x)),
    )
    yield "irregular-jet-one-scale", operator, y, {}, good, eq((u + v) * growing)
    yield (
        "irregular-jet-wrong-scale",
        operator,
        y,
        {},
        good,
        eq(u * ordinary + v * (1 + tail) * s.exp(-k / x)),
    )
    yield (
        "irregular-jet-rank",
        operator,
        y,
        {},
        good,
        eq(u * v * ordinary + v * growing),
    )
    ramified = dy.diff(x) + 3 * dy / (2 * x) - k**2 * y / (4 * x**3)
    plus, minus = (1 + tail) * s.exp(k / s.sqrt(x)), (1 + tail) * s.exp(-k / s.sqrt(x))
    yield (
        "ramified-jet-residual",
        ramified,
        y,
        {},
        eq(u * plus + v * minus),
        eq(u * plus + v * (1 + s.sqrt(x) + tail) * s.exp(-k / s.sqrt(x))),
    )

    euler = x**2 * dy.diff(x) + x * dy - s.Rational(1, 9) * y
    up, down = x ** s.Rational(1, 3), x ** -s.Rational(1, 3)
    body = u * up + v * down
    yield (
        "indicial-jet-collapse",
        euler,
        y,
        {},
        eq(body + tail),
        eq((u + v) * up + tail),
    )
    yield (
        "indicial-jet-coefficient",
        euler,
        y,
        {},
        eq(body + tail),
        eq(body + k * u * x * up + tail),
    )
    yield (
        "indicial-jet-power",
        euler,
        y,
        {},
        eq(body + tail),
        eq(u * x ** s.Rational(2, 3) + v * down + tail),
    )


def verdict(ode, func, ics, answer, s, *, seed):
    if isinstance(answer, s.Equality) and answer.has(s.Order):
        return verify_jet(ode, answer, func, ics, s)["verdict"]
    sym = symbolic(ode, answer, func, ics, s)
    num = numeric(ode, answer, func, ics, s, seed)
    return classify(
        {"returned": True}, {"verification_result": sym}, {"verification_result": num}
    )
