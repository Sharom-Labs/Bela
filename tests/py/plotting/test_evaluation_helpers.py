"""Compare the native plotting evaluation protocols with the installed source."""

import importlib
import warnings

import pytest

np = pytest.importorskip("numpy")


def result(module, operation):
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        try:
            value = operation(importlib.import_module(module + ".plotting.series"))
            array = np.asarray(value)
            data = array.shape, str(array.dtype), repr(array.tolist())
            outcome = "value", data
        except Exception as error:  # noqa: BLE001 - compare source exception parity
            outcome = "error", type(error).__name__, str(error)
    return outcome, [(type(w.message).__name__, str(w.message)) for w in seen]


def compare(operation):
    expected = result("sympy", operation)
    actual = result("sympy_bela.sympy", operation)
    assert actual == expected


@pytest.mark.parametrize(
    "case",
    [
        "vector",
        "scalar",
        "broadcast",
        "zero_division",
        "overflow",
        "fallback",
        "explicit_sympy",
        "missing_fallback",
        "missing_explicit",
        "fallback_error",
    ],
)
def test_uniform(case):
    def operation(s):
        def fail(*args):
            raise ValueError("requested failure")

        def division(x):
            return 1 / float(x)

        def overflow(x):
            raise OverflowError("too big")

        if case == "vector":
            return s._uniform_eval(lambda x: x * x + 1j, None, np.array([-1, 0, 2]))
        if case == "scalar":
            return s._uniform_eval(lambda: 3, None)
        if case == "broadcast":
            return s._uniform_eval(
                lambda x, y: x + y, None, np.array([[1], [2]]), np.array([3, 4, 5])
            )
        if case == "zero_division":
            return s._uniform_eval(division, None, np.array([-1, 0, 1]))
        if case == "overflow":
            return s._uniform_eval(overflow, None, np.array([0, 1]))
        if case == "fallback":
            return s._uniform_eval(
                fail, lambda x: x + 2, np.array([1, 2]), modules="other"
            )
        if case == "explicit_sympy":
            return s._uniform_eval(
                fail, lambda x: x + 2, np.array([1, 2]), modules="sympy"
            )
        if case == "missing_fallback":
            return s._uniform_eval(fail, None, np.array([1, 2]))
        if case == "missing_explicit":
            return s._uniform_eval(fail, None, np.array([1, 2]), modules="sympy")
        return s._uniform_eval(fail, fail, np.array([1, 2]))

    compare(operation)


@pytest.mark.parametrize(
    "value",
    [
        0,
        2.5,
        complex(2, 1e-9),
        complex(2, 2e-8),
        complex(2, -5),
        complex(float("nan"), 1),
        complex(1, float("nan")),
    ],
)
def test_adaptive(value):
    compare(lambda s: s._adaptive_eval(lambda x: value, 0))


@pytest.mark.parametrize("value", ["real", "imag", "abs", "arg", None, "other", 2])
def test_wrapper(value):
    compare(lambda s: s._get_wrapper_for_expr(value))


def test_native_symbolic_adaptive():
    def operation(s):
        dialect = "sympy_bela.sympy" if s.__name__.startswith("sympy_bela.") else "sympy"
        m = importlib.import_module(dialect)
        return s._adaptive_eval(lambda x: m.sqrt(2), 0)

    compare(operation)


@pytest.mark.parametrize("case", ["base_exception", "false_error", "error_bool_raises"])
def test_exception_protocol(case):
    def operation(s):
        class FalseError(ValueError):
            def __bool__(self):
                return False

        class BadBoolError(ValueError):
            def __bool__(self):
                raise TypeError("truth check failed")

        def fail(*args):
            cls = {
                "base_exception": SystemExit,
                "false_error": FalseError,
                "error_bool_raises": BadBoolError,
            }[case]
            raise cls("requested failure")

        try:
            return s._uniform_eval(fail, lambda x: x + 2, np.array([1, 2]))
        except BaseException as error:  # noqa: BLE001 - explicitly test SystemExit propagation
            return type(error).__name__, str(error)

    compare(operation)
