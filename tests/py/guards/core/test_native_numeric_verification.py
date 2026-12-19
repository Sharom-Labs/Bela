"""Numerical verification uses one shared kernel and the owning random stream."""

import importlib
import json

import pytest
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display


@pytest.fixture(autouse=True)
def restore_streams():
    module = importlib.import_module("sympy_bela.sympy.core.random")
    state = module.rng.getstate(), module._assumptions_rng.getstate()
    yield
    module.rng.setstate(state[0])
    module._assumptions_rng.setstate(state[1])


def outcome(module, f, g, z=None, **kwargs):
    random = importlib.import_module(module.__name__ + ".core.random")
    random.seed(37)
    namespace = vars(module).copy()
    namespace.update(zip(("x", "y"), module.symbols("x y")))
    try:
        result = random.verify_numerically(
            eval(f, namespace),
            eval(g, namespace),
            eval(z, namespace) if z else None,
            **kwargs,
        )
        result = (type(result).__name__, str(result))
    except (TypeError, ValueError, AttributeError) as error:
        result = (type(error).__name__, str(error))
    return result, random.rng.getstate()


@pytest.mark.parametrize(
    "f,g,z,kwargs",
    [
        ("sin(x)**2 + cos(x)**2", "1", "x", {}),
        ("x + y", "y + x", None, {}),
        ("x + y", "x - y", "[x, y]", {}),
        ("x", "x + 1", "x", {}),
        ("x", "x + Rational(1, 1000)", "x", {"tol": 0.01}),
        ("x", "x + Rational(1, 1000)", "x", {"tol": 0.000001}),
        ("x", "x", "[x, x]", {}),
        ("x", "x", "iter([x])", {}),
        ("x", "x", "[]", {}),
        ("0", "0", None, {}),
        ("1", "2", None, {}),
        ("x", "x", "3", {}),
        ("x", "x", "x", {"a": "bad"}),
        ("x", "x", "x", {"b": "bad"}),
        ("[]", "1", "[]", {}),
        ("[]", "1", None, {}),
        ("x", "x", "x", {"tol": "bad"}),
        ("exp(x)", "exp(x)", None, {"a": 1, "b": 0, "c": 1, "d": 0}),
    ],
)
def test_verify_matches_sympy_and_stream(f, g, z, kwargs, stored_sympy_reference):
    def reference():
        import sympy

        return outcome(sympy, f, g, z, **kwargs)

    expected = stored_sympy_reference(
        "[(type, str) of verify_numerically(f, g, z, **kwargs) or its error,"
        " rng.getstate()] after seed(37)",
        {"f": f, "g": g, "z": z, "kwargs": kwargs},
        reference,
    )
    actual = json.loads(json.dumps(outcome(sympy_bela, f, g, z, **kwargs)))
    assert_relational_display(actual, expected)
