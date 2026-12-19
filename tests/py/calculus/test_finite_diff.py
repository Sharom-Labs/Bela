"""calculus.finite_diff: differentiate_finite option forwarding and
derivative replacement, its raw-input errors, and finite_diff_weights'
table element types, against SymPy."""

import importlib
import warnings

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def outcome(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "text", ["sin(x)", "f(x)*g(x)", "f(x)*Derivative(g(x),x)", "f(x,y)"]
)
@pytest.mark.parametrize("points", ["1", "h", "[x-h,x+h]"])
@pytest.mark.parametrize("evaluate", [False, True])
@pytest.mark.parametrize("x0", [None, 0])
def test_differentiate(text, points, evaluate, x0):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.calculus.finite_diff"
        ).differentiate_finite
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return outcome(
                lambda: fn(
                    lib.sympify(text),
                    lib.Symbol("x"),
                    points=lib.sympify(points),
                    x0=x0,
                    evaluate=evaluate,
                )
            )

    assert run(sr) == run(sp)


@pytest.mark.parametrize("value", [0, None, [], "x"])
def test_raw_input_errors(value):
    def run(lib):
        fn = importlib.import_module(
            f"{lib.__name__}.calculus.finite_diff"
        ).differentiate_finite
        return outcome(lambda: fn(value))

    assert run(sr) == run(sp)


def _typed(v):
    # The result with every leaf's type: Python ints and SymPy Integers
    # print alike.
    if isinstance(v, (list, tuple)):
        return type(v).__name__, [_typed(i) for i in v]
    return type(v).__name__, str(v)


@pytest.mark.parametrize(
    "args",
    [
        (0, [0], 0),
        (1, [0, 1], 0),
        (2, [-1, 0, 1], 0),
        (0, [1, 2], 0),
        (3, [0, 1, 2, 3, 4], "x"),
        (1, [], 0),
    ],
)
def test_finite_diff_weights_keeps_python_int_zeros(args):
    # SymPy's table starts as Python int zeros and only some entries are
    # assigned SymPy numbers; an empty x_list is an IndexError.
    def weights(lib):
        order, xs, x0 = args
        x0 = lib.Symbol("x") if x0 == "x" else x0
        try:
            return _typed(lib.finite_diff_weights(order, xs, x0))
        except IndexError as e:
            return "IndexError", str(e)

    assert weights(sr) == weights(sp)
