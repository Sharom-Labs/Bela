"""TransferFunctionMatrix constructors and entrywise live-oracle checks."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def normalize(m, value):
    if isinstance(value, (tuple, list)):
        return tuple(normalize(m, v) for v in value)
    if isinstance(value, (set, frozenset)):
        return tuple(sorted(normalize(m, v) for v in value))
    if isinstance(value, m.Basic):
        return m.srepr(value)
    return value


def compare(operation):
    def run(m):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s, t = m.symbols("s t")
        a = c.TransferFunction(s + 1, s**2 + 1, s)
        b = c.TransferFunction(2, 1, s)
        obj = c.TransferFunctionMatrix([[a, b], [c.TransferFunction(t, 1, s), a]])
        try:
            out = operation(m, c, s, t, a, b, obj)
        except (
            TypeError,
            ValueError,
            AttributeError,
            IndexError,
            m.SympifyError,
        ) as exc:
            return ("error", type(exc).__name__)
        return ("ok", normalize(m, out))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation",
    [
        lambda m, c, s, t, a, b, obj: (
            obj.args,
            obj.var,
            obj.shape,
            obj.num_inputs,
            obj.num_outputs,
            obj.is_SISO,
        ),
        lambda m, c, s, t, a, b, obj: obj._expr_mat,
        lambda m, c, s, t, a, b, obj: obj.func(*obj.args),
        lambda m, c, s, t, a, b, obj: obj.free_symbols,
        lambda m, c, s, t, a, b, obj: obj.is_commutative,
        lambda m, c, s, t, a, b, obj: obj.doit(),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix(((a, b),)),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix(m.Tuple(m.Tuple(a, b))),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([[]]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([a]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([[1]]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([[a, 1]]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix([[a], [a, b]]),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix(
            [[a, c.TransferFunction(1, t, t)]]
        ),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix(
            [[c.Series(a, b), c.Parallel(a, b)]]
        ).doit(),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix.from_Matrix(
            m.Matrix([[s / t, 1], [0, s + 1]]), s
        ),
        lambda m, c, s, t, a, b, obj: -obj,
        lambda m, c, s, t, a, b, obj: obj.transpose(),
        lambda m, c, s, t, a, b, obj: obj._flat(),
        lambda m, c, s, t, a, b, obj: obj.elem_poles(),
        lambda m, c, s, t, a, b, obj: obj.elem_zeros(),
        lambda m, c, s, t, a, b, obj: obj.eval_frequency(1 + m.I),
        lambda m, c, s, t, a, b, obj: obj.evalf(8),
        lambda m, c, s, t, a, b, obj: obj.evalf(30, subs={t: 2}),
        lambda m, c, s, t, a, b, obj: obj.simplify(),
        lambda m, c, s, t, a, b, obj: m.simplify(obj),
        lambda m, c, s, t, a, b, obj: c.TransferFunctionMatrix(
            [[c.TransferFunction((s - 1) * (s + 1), (s - 1) * (s + 2), s)]]
        ).simplify(),
        lambda m, c, s, t, a, b, obj: obj.expand(),
        lambda m, c, s, t, a, b, obj: obj.subs(t, 2),
        lambda m, c, s, t, a, b, obj: obj.subs(s, t),
        lambda m, c, s, t, a, b, obj: obj.xreplace({s: t}),
    ],
)
def test_matrix_operations(operation):
    compare(operation)


@pytest.mark.parametrize(
    "key",
    [
        0,
        -1,
        (0, 0),
        (1, 1),
        slice(None),
        (slice(None), 0),
        (0, slice(None)),
        (slice(None), slice(0, 1)),
        4,
    ],
)
def test_matrix_indexing(key):
    compare(lambda m, c, s, t, a, b, obj: obj[key])


@pytest.mark.parametrize("printer", ["str", "srepr", "latex", "ascii", "unicode"])
def test_matrix_prints(printer):
    def operation(m, c, s, t, a, b, obj):
        if printer == "str":
            return str(obj)
        if printer in ("ascii", "unicode"):
            return m.pretty(obj, use_unicode=printer == "unicode", wrap_line=False)
        return getattr(m, printer)(obj)

    compare(operation)


@pytest.mark.parametrize(
    "operation", ["shape", "simplify", "latex", "ascii", "unicode"]
)
def test_mutable_expression_matrix(operation):
    def run(m, c, s, t, a, b, obj):
        obj._expr_mat = m.ImmutableMatrix([[t**2 / (t + 1)]])
        if operation == "shape":
            return (obj.shape, obj.num_inputs, obj.num_outputs, obj.var)
        if operation == "simplify":
            return m.simplify(obj)
        if operation in ("ascii", "unicode"):
            return m.pretty(obj, use_unicode=operation == "unicode", wrap_line=False)
        return m.latex(obj)

    compare(run)


@pytest.mark.parametrize("text", ["[[s,1/s],[1/(s+1),s]]", "[[0]]", "[]", "[[]]"])
def test_from_matrix(text):
    results = []
    for m in (sympy, sympy_bela):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s = m.Symbol("s")
        matrix = m.Matrix(eval(text, {"s": s}))
        try:
            result = (
                str(c.TransferFunctionMatrix.from_Matrix(matrix, s)),
                str(c.TransferFunctionMatrix.from_Matrix(matrix, s).args),
            )
        except (TypeError, ValueError, IndexError, AttributeError) as exc:
            result = (type(exc).__name__, str(exc))
        results.append(result)
    assert results[0] == results[1]
