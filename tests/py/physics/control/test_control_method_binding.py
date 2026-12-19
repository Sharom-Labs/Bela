"""Control class methods called unbound with bad arguments, and their
signatures, against SymPy: the same error type and message."""

import importlib
import inspect

import pytest


def lti(root):
    return importlib.import_module(root + ".physics.control.lti")


def outcome(root, name, method, args, kw):
    try:
        return "ok", str(getattr(getattr(lti(root), name), method)(*args, **kw))
    except (TypeError, AttributeError, ValueError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


DOIT_ARGS = [([], {}), ([None], {}), ([None, 1], {}), ([], {"bad": 1})]
CASES = (
    [
        (name, "doit", args, kw)
        for name in ("Series", "Parallel")
        for args, kw in DOIT_ARGS + [([None], {"ignored": True})]
    ]
    + [
        (name, "to_expr", args, kw)
        for name in ("Series", "Parallel")
        for args, kw in [
            ([], {}),
            ([None], {}),
            ([42], {}),
            ([None, 1], {}),
            ([None], {"unexpected": 1}),
        ]
    ]
    + [
        (name, "doit", args, kw)
        for name in ("Feedback", "MIMOParallel")
        for args, kw in [
            ([], {}),
            ([None], {}),
            ([None, 1, 2, 3], {}),
            ([None], {"ignored": True}),
        ]
    ]
    + [("Feedback", "to_expr", args, kw) for args, kw in DOIT_ARGS]
    + [
        ("TransferFunctionMatrix", "from_Matrix", args, kw)
        for args, kw in [
            ([], {}),
            ([None], {}),
            ([None, None, None], {}),
            ([None, None], {}),
            ([None, None], {"wrong": 1}),
        ]
    ]
)


@pytest.mark.parametrize("name,method,args,kw", CASES)
def test_unbound_method_errors(name, method, args, kw):
    assert outcome("sympy_bela", name, method, args, kw) == outcome(
        "sympy", name, method, args, kw
    )


@pytest.mark.parametrize(
    "name,method",
    [
        ("Series", "to_expr"),
        ("Parallel", "to_expr"),
        ("TransferFunctionMatrix", "from_Matrix"),
    ],
)
def test_signatures(name, method):
    actual = getattr(getattr(lti("sympy_bela"), name), method)
    expected = getattr(getattr(lti("sympy"), name), method)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
