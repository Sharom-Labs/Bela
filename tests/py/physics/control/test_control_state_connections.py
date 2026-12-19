"""Live state connection flags, block assembly and mixed representations."""

import pytest

from tests.py.physics.control.test_control_mimo import compare


def states(m, c, mimo=False):
    x = c.StateSpace(
        m.Matrix([[0, 1], [-2, -3]]),
        m.eye(2) if mimo else m.Matrix([0, 1]),
        m.eye(2) if mimo else m.Matrix([[1, 0]]),
        m.zeros(2) if mimo else m.Matrix([0]),
    )
    y = c.StateSpace(
        m.eye(2),
        m.eye(2) if mimo else m.Matrix([1, 0]),
        m.eye(2) if mimo else m.Matrix([[0, 1]]),
        m.eye(2) if mimo else m.Matrix([1]),
    )
    return x, y


@pytest.mark.parametrize(
    "kind",
    ["Series", "Parallel", "MIMOSeries", "MIMOParallel", "Feedback", "MIMOFeedback"],
)
@pytest.mark.parametrize(
    "action",
    [
        "args",
        "doit",
        "evaluate",
        "rewrite",
        "simplify",
        "neg",
        "one",
        "three",
        "repr",
        "str",
        "srepr",
        "subs",
    ],
)
def test_connections(kind, action):
    def operation(m, c, s, t, a, b):
        x, y = states(m, c, kind.startswith("MIMO"))
        cls = getattr(c, kind)
        fb = kind.endswith("Feedback")
        if action == "one":
            return cls(x).doit()
        if action == "three":
            return cls(x, y, x).doit()
        if action == "evaluate" and not fb:
            return cls(x, y, evaluate=True)
        h = cls(x, y)
        if action == "args":
            return (h.args, h.is_StateSpace_object)
        if action == "doit" or action == "evaluate":
            return h.doit()
        if action == "rewrite":
            return h.rewrite(
                c.TransferFunctionMatrix
                if kind.startswith("MIMO")
                else c.TransferFunction
            )
        if action == "simplify":
            return h.simplify()
        if action == "neg":
            return -h
        if action == "repr":
            return repr(h)
        if action == "str":
            return str(h)
        if action == "srepr":
            return m.srepr(h)
        return h.subs(s, t)

    key = (
        ("test_control_state_connections", action)
        if kind == "Series" and action in {"one", "three"}
        else None
    )
    compare(operation, correction_key=key)


@pytest.mark.parametrize("kind", ["Series", "Parallel", "Feedback"])
@pytest.mark.parametrize("reverse", [False, True])
@pytest.mark.parametrize("action", ["doit", "rewrite", "simplify"])
def test_mixed(kind, reverse, action):
    def operation(m, c, s, t, a, b):
        x, _y = states(m, c)
        tf = c.TransferFunction(s, s + 1, s)
        h = getattr(c, kind)(*((tf, x) if reverse else (x, tf)))
        if action == "rewrite":
            return h.rewrite(c.TransferFunction)
        return getattr(h, action)()

    compare(operation)


@pytest.mark.parametrize("kind", ["Feedback", "MIMOFeedback"])
@pytest.mark.parametrize("sign", [1, -1, True, False, 0])
def test_feedback_signs(kind, sign):
    def operation(m, c, s, t, a, b):
        x, y = states(m, c, kind == "MIMOFeedback")
        return getattr(c, kind)(x, y, sign).doit()

    compare(operation)


@pytest.mark.parametrize(
    "kind",
    ["Series", "Parallel", "MIMOSeries", "MIMOParallel", "Feedback", "MIMOFeedback"],
)
@pytest.mark.parametrize("printer", ["latex", "ascii", "unicode"])
def test_prints(kind, printer):
    def operation(m, c, s, t, a, b):
        x, y = states(m, c, kind.startswith("MIMO"))
        h = getattr(c, kind)(x, y)
        if printer == "latex":
            return m.latex(h)
        return m.pretty(h, use_unicode=printer == "unicode", wrap_line=False)

    compare(operation)


@pytest.mark.parametrize("kind", ["MIMOSeries", "MIMOParallel", "MIMOFeedback"])
@pytest.mark.parametrize("action", ["doit", "simplify", "rewrite"])
def test_mixed_mimo(kind, action):
    def operation(m, c, s, t, a, b):
        x, _y = states(m, c, True)
        h = getattr(c, kind)(x, a)
        if action == "rewrite":
            return h.rewrite(c.TransferFunctionMatrix)
        return getattr(h, action)()

    compare(operation)


@pytest.mark.parametrize(
    "kind",
    ["Series", "Parallel", "MIMOSeries", "MIMOParallel", "Feedback", "MIMOFeedback"],
)
def test_class_flag_history(kind):
    def operation(m, c, s, t, a, b):
        mimo = kind.startswith("MIMO")
        x, y = states(m, c, mimo)
        u, v = (
            (a, b)
            if mimo
            else (c.TransferFunction(s, s + 1, s), c.TransferFunction(1, s + 2, s))
        )
        before = getattr(c, kind)(u, v)
        _after = getattr(c, kind)(x, y)
        return before.doit()

    compare(operation)


@pytest.mark.parametrize(
    "kind",
    ["Series", "Parallel", "MIMOSeries", "MIMOParallel", "Feedback", "MIMOFeedback"],
)
@pytest.mark.parametrize("action", ["doit", "simplify"])
def test_symbolic_blocks(kind, action):
    def operation(m, c, s, t, a, b):
        x = c.StateSpace(
            m.Matrix([[s]]), m.Matrix([[s + 1]]), m.Matrix([[t]]), m.Matrix([[t - 1]])
        )
        y = c.StateSpace(
            m.Matrix([[s - 1]]),
            m.Matrix([[t + 1]]),
            m.Matrix([[s * t]]),
            m.Matrix([[s + t]]),
        )
        return getattr(getattr(c, kind)(x, y), action)()

    compare(operation)


@pytest.mark.parametrize(
    "kind",
    ["Series", "Parallel", "MIMOSeries", "MIMOParallel", "Feedback", "MIMOFeedback"],
)
def test_bad_dimensions(kind):
    def operation(m, c, s, t, a, b):
        x, _y = states(m, c)
        z = c.StateSpace(m.eye(2), m.eye(2), m.eye(2), m.zeros(2))
        return getattr(c, kind)(x, z)

    compare(operation)


@pytest.mark.parametrize(
    "kind,sign", [("MIMOFeedback", -1), ("MIMOFeedback", 1), ("MIMOSeries", None)]
)
def test_state_doit_cancel_flags(kind, sign):
    def operation(m, c, s, t, a, b):
        if kind == "MIMOSeries":
            first = c.StateSpace(m.Matrix([[-1]]), m.Matrix([[1]]), m.Matrix([[2]]))
            second = c.StateSpace(m.Matrix([[-2]]), m.Matrix([[3]]), m.Matrix([[1]]))
            return c.MIMOSeries(first, second).doit(cancel=True)
        g = c.StateSpace(-m.eye(2), m.eye(2), 2 * m.eye(2), m.zeros(2))
        h = c.StateSpace(-2 * m.eye(2), m.eye(2), m.eye(2), m.eye(2))
        return c.MIMOFeedback(g, h, sign).doit(cancel=True, expand=True)

    compare(operation)
