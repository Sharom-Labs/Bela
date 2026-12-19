"""MIMO connection algorithms, order and forms against the live oracle."""

import hashlib
import importlib
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def normalize(m, v):
    if isinstance(v, (tuple, list)):
        return tuple(normalize(m, x) for x in v)
    if isinstance(v, (set, frozenset)):
        return tuple(sorted(normalize(m, x) for x in v))
    if isinstance(v, m.Basic):
        return m.srepr(v)
    return v


def compare(
    operation, *, reference=None, case=None, adoption=None, correction_key=None
):
    def run(m):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s, t = m.symbols("s t")
        a = c.TransferFunctionMatrix.from_Matrix(
            m.Matrix([[1 / (s + 1), 1], [0, 1 / s]]), s
        )
        b = c.TransferFunctionMatrix.from_Matrix(m.Matrix([[s, 0], [1, 1]]), s)
        try:
            out = operation(m, c, s, t, a, b)
        except (
            TypeError,
            ValueError,
            AttributeError,
            IndexError,
            NotImplementedError,
            m.matrices.exceptions.ShapeError,
        ) as e:
            return ("error", type(e).__name__)
        return ("ok", normalize(m, out))

    if reference is None:
        # Stateful constructor/callback oracles must execute on both engines.
        actual, expected = run(sympy_bela), run(sympy)
        if correction_key is not None:
            from verified_sympy_bugs import corrected

            expected = corrected(correction_key, expected)
        if adoption is not None:
            assert expected == ("ok", adoption["sympy_1_14"])
            expected = ("ok", adoption["master_114_order"])
        assert actual == expected
    else:
        assert adoption is None
        # Explicit opt-in only for pure computations. Serialize the existing
        # normalized result; never retain native objects or bela answers.
        case = (case, hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
        expected = reference.expected(case, lambda: repr(run(sympy)))
        actual = reference.measure("sympy_bela", case, lambda: repr(run(sympy_bela)))
        assert actual == expected


@pytest.mark.parametrize(
    "operation",
    [
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, c.MIMOSeries(a, b)),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, c.MIMOParallel(a, b)),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b, evaluate=True),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b, evaluate=True),
        lambda m, c, s, t, a, b: (
            c.MIMOSeries(a, b).shape,
            c.MIMOSeries(a, b).is_SISO,
            c.MIMOSeries(a, b).var,
        ),
        lambda m, c, s, t, a, b: (a + b, a - b, a * b),
        lambda m, c, s, t, a, b: (a + c.MIMOParallel(a, b), a * c.MIMOSeries(a, b)),
        lambda m, c, s, t, a, b: (c.MIMOSeries(a, b) + a, c.MIMOSeries(a, b) * a),
        lambda m, c, s, t, a, b: (c.MIMOParallel(a, b) + a, c.MIMOParallel(a, b) * a),
        lambda m, c, s, t, a, b: (-c.MIMOSeries(a, b), -c.MIMOParallel(a, b)),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b).doit(),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b).doit(cancel=True),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b).doit(),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b).simplify(),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b).simplify(),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b).rewrite(c.TransferFunctionMatrix),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b).rewrite(c.TransferFunctionMatrix),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b).xreplace({s: t}),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, b).subs(s, t),
        lambda m, c, s, t, a, b: c.MIMOSeries(),
        lambda m, c, s, t, a, b: c.MIMOParallel(),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, 1),
        lambda m, c, s, t, a, b: c.MIMOParallel(a, c.TransferFunction(1, s, s)),
        lambda m, c, s, t, a, b: c.MIMOParallel(
            a, c.TransferFunctionMatrix([[c.TransferFunction(1, s, s)]])
        ),
        lambda m, c, s, t, a, b: c.MIMOSeries(
            a, c.TransferFunctionMatrix([[c.TransferFunction(1, s, s)]])
        ),
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b.xreplace({s: t})),
        lambda m, c, s, t, a, b: a + 2,
        lambda m, c, s, t, a, b: 2 + a,
        lambda m, c, s, t, a, b: a * 2,
        lambda m, c, s, t, a, b: c.MIMOSeries(a, b) / a,
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).sensitivity,
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).doit(),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b, 1).doit(cancel=False),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).doit(cancel=False, expand=True),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).rewrite(c.TransferFunctionMatrix),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).simplify(),
        lambda m, c, s, t, a, b: -c.MIMOFeedback(a, b),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b).func(*c.MIMOFeedback(a, b).args),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b, True),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b, True).xreplace({s: t}),
        lambda m, c, s, t, a, b: c.MIMOFeedback(1, b),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, 1),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, b, 0),
        lambda m, c, s, t, a, b: c.MIMOFeedback(a, c.MIMOParallel(a, b)),
        lambda m, c, s, t, a, b: c.MIMOFeedback(
            c.TransferFunctionMatrix.from_Matrix(m.eye(2), s),
            c.TransferFunctionMatrix.from_Matrix(m.eye(2), s),
            1,
        ),
        lambda m, c, s, t, a, b: c.MIMOSeries(c.MIMOFeedback(a, b), a).doit(),
        lambda m, c, s, t, a, b: c.MIMOParallel(c.MIMOFeedback(a, b), a),
    ],
)
def test_operations(operation):
    compare(operation)


@pytest.mark.parametrize(
    "kind", ["series", "parallel", "nested", "feedback", "positive_feedback"]
)
@pytest.mark.parametrize("printer", ["str", "srepr", "latex", "ascii", "unicode"])
def test_printing(kind, printer):
    def operation(m, c, s, t, a, b):
        obj = {
            "series": lambda: c.MIMOSeries(a, b),
            "parallel": lambda: c.MIMOParallel(a, b),
            "nested": lambda: c.MIMOSeries(c.MIMOParallel(a, b), a),
            "feedback": lambda: c.MIMOFeedback(a, b),
            "positive_feedback": lambda: c.MIMOFeedback(a, b, 1),
        }[kind]()
        if printer == "str":
            return str(obj)
        if printer in ("ascii", "unicode"):
            return m.pretty(obj, use_unicode=printer == "unicode", wrap_line=False)
        return getattr(m, printer)(obj)

    compare(operation)


@pytest.mark.parametrize(
    "action", ["construct", "sensitivity", "doit", "series", "parallel"]
)
def test_rectangular_feedback(action):
    def operation(m, c, s, t, a, b):
        row = c.TransferFunctionMatrix.from_Matrix(m.Matrix([[1 / s, 1]]), s)
        col = c.TransferFunctionMatrix.from_Matrix(m.Matrix([[s], [1]]), s)
        fb = c.MIMOFeedback(row, col)
        if action == "construct":
            return (fb.args, fb.num_inputs, fb.num_outputs)
        if action == "sensitivity":
            return fb.sensitivity
        if action == "doit":
            return fb.doit()
        if action == "series":
            return c.MIMOSeries(fb, a).doit()
        return c.MIMOParallel(fb, row)

    compare(operation)


@pytest.mark.parametrize("mutable", [False, True])
@pytest.mark.parametrize("empty", [False, True])
@pytest.mark.parametrize("reverse", [False, True])
def test_boolean_matrix_scalars(mutable, empty, reverse):
    def operation(m, c, s, t, a, b):
        mat = (
            (m.Matrix if mutable else m.ImmutableMatrix)(0, 0, [])
            if empty
            else (m.Matrix if mutable else m.ImmutableMatrix)([[1, s]])
        )
        return True * mat if reverse else mat * True

    compare(operation)


@pytest.mark.parametrize("cancel", [False, True])
@pytest.mark.parametrize("expand", [False, True])
@pytest.mark.parametrize("sign", [-1, 1])
def test_mimo_feedback_doit_flags(cancel, expand, sign):
    out = []
    for m in (sympy, sympy_bela):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s = m.Symbol("s")
        g = c.TransferFunctionMatrix.from_Matrix(
            m.Matrix([[s / (1 - s), 1 / s], [5, (s - 1) / s]]), s
        )
        h = c.TransferFunctionMatrix.from_Matrix(m.Matrix([[5, 0], [0, 0]]), s)
        result = c.MIMOFeedback(g, h, sign).doit(
            cancel=cancel, expand=expand, ignored=True
        )
        out.append(m.srepr(result))
    assert out[0] == out[1]


def cancelling_series(m):
    c = importlib.import_module(m.__name__ + ".physics.control.lti")
    s = m.Symbol("s")
    left = c.TransferFunctionMatrix([[c.TransferFunction(s - 1, s + 1, s)]])
    right = c.TransferFunctionMatrix([[c.TransferFunction(s + 1, s - 1, s)]])
    return c.MIMOSeries(left, right)


@pytest.mark.parametrize("cancel", [False, True, None])
def test_mimo_series_doit_cancel(cancel):
    answers = [str(cancelling_series(m).doit(cancel=cancel)) for m in (sympy, sympy_bela)]
    assert answers[0] == answers[1]
    if cancel:
        assert answers[0] == "TransferFunctionMatrix(((TransferFunction(1, 1, s),),))"
    else:
        assert "(s - 1)*(s + 1)" in answers[0]
