"""PIDController gain metadata, reconstruction and inherited operations."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def normalized(m, value):
    if isinstance(value, (tuple, list)):
        return tuple(normalized(m, v) for v in value)
    if isinstance(value, (set, frozenset)):
        return tuple(sorted(normalized(m, v) for v in value))
    if isinstance(value, m.Basic):
        return m.srepr(value)
    return value


def compare(operation):
    def run(m):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s, t = m.symbols("s t")
        p = c.PIDController()
        try:
            result = operation(m, c, s, t, p)
        except (TypeError, ValueError, AttributeError, m.SympifyError) as exc:
            return ("error", type(exc).__name__)
        return ("ok", normalized(m, result))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation",
    [
        lambda m, c, s, t, p: (p.args, p.kp, p.ki, p.kd, p.tf, p.var),
        lambda m, c, s, t, p: (p.func(*p.args), p.xreplace({s: t})),
        lambda m, c, s, t, p: (p.subs(s, t), p.subs(m.Symbol("kp"), 2)),
        lambda m, c, s, t, p: p.doit(),
        lambda m, c, s, t, p: p.simplify(),
        lambda m, c, s, t, p: p.expand(),
        lambda m, c, s, t, p: p.evalf(9),
        lambda m, c, s, t, p: c.PIDController(tf=m.Symbol("tf")).evalf(9),
        lambda m, c, s, t, p: p.eval_frequency(1 + m.I),
        lambda m, c, s, t, p: (p.is_proper, p.is_strictly_proper, p.is_biproper),
        lambda m, c, s, t, p: (
            p.free_symbols,
            p.is_number,
            p.is_commutative,
            p.is_SISO,
        ),
        lambda m, c, s, t, p: (p + c.TransferFunction(1, s + 1, s)).doit(),
        lambda m, c, s, t, p: (p * c.TransferFunction(1, s + 1, s)).doit(),
        lambda m, c, s, t, p: c.Feedback(p, c.TransferFunction(1, s + 1, s)).doit(),
        lambda m, c, s, t, p: p == c.TransferFunction(*p.args),
        lambda m, c, s, t, p: c.PIDController(var=1),
        lambda m, c, s, t, p: c.PIDController(var="s"),
        lambda m, c, s, t, p: c.PIDController(1, 2, 3, 4, t),
        lambda m, c, s, t, p: c.PIDController(
            m.Float("1.25"), 2, 3, m.Rational(1, 4), t
        ),
        lambda m, c, s, t, p: c.PIDController(0, 0, 0),
        lambda m, c, s, t, p: c.PIDController(ki=None),
        lambda m, c, s, t, p: c.PIDController(kp=True),
        lambda m, c, s, t, p: c.bilinear(p, m.Rational(1, 10)),
    ],
)
def test_pid_operations(operation):
    compare(operation)


@pytest.mark.parametrize(
    "printer", ["str", "repr", "srepr", "latex", "ascii", "unicode"]
)
@pytest.mark.parametrize("mutation", [False, True])
def test_pid_prints(printer, mutation):
    def operation(m, c, s, t, p):
        if mutation:
            p._kp = 2
        if printer == "str":
            return str(p)
        if printer == "repr":
            return repr(p)
        if printer in ("ascii", "unicode"):
            return m.pretty(p, use_unicode=printer == "unicode", wrap_line=False)
        return getattr(m, printer)(p)

    compare(operation)


def test_equal_pid_instances_keep_metadata():
    def operation(m, c, s, t, p):
        a = c.PIDController(s, 0, 0)
        b = c.PIDController(0, 0, 1)
        return (
            a == b,
            hash(a) == hash(b),
            str(a),
            str(b),
            m.srepr(a),
            m.srepr(b),
            str(c.Series(a, b)),
        )

    compare(operation)
