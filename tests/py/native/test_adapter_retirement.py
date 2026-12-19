"""AR1: preserve the exact main c8b7510ba installation and borrowed-call surface."""

import importlib
import json
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela

BASELINE = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("adapter_retirement_main.json")
    .read_text()
)
ENDPOINTS = sorted(BASELINE)


def endpoint(path):
    module, name = path.rsplit(".", 1)
    return getattr(importlib.import_module(module), name)


def cases(name):
    x, y = sympy_bela.Symbol("x"), sympy_bela.Symbol("y")
    result = [
        ([], {}),
        ([x], {}),
        ([x, y, x], {}),
        ([x], {"bogus": 1}),
        ([], {"bogus": 1}),
        ([x], {"expr": y}),
        ([x], {"item": y}),
        ([x], {"exprs": y}),
        ([None], {}),
        ([1], {}),
        ([x, False], {}),
        ([x, 3], {}),
    ]
    if name == "common_assumptions":
        result += [
            ([[x, y]], {}),
            ([[sympy_bela.Integer(1), sympy_bela.Integer(2)]], {}),
            ([[x, y]], {"check": ["real"]}),
        ]
    elif name == "assumptions":
        result += [([x], {"_check": ["real", "positive"]}), ([sympy_bela.Integer(1)], {})]
    else:
        result += [
            ([["a", x, None]], {}),
            ([x], {"order": "lex"}),
            ([x], {"order": False}),
        ]
    return result


@pytest.mark.parametrize("path", ENDPOINTS)
def test_main_borrowed_calls_and_errors(path):
    function = endpoint(path)
    inputs = cases(path.rsplit(".", 1)[-1])
    expected = BASELINE[path]["cases"]
    assert len(inputs) == len(expected)
    for (args, keywords), frozen in zip(inputs, expected, strict=True):
        assert repr(args) == frozen["args"]
        assert repr(keywords) == frozen["kw"]
        try:
            value = function(*args, **keywords)
        except TypeError as error:
            observed = {"error": type(error).__name__, "message": str(error)}
        else:
            observed = {"value": repr(value), "type": type(value).__name__}
        assert observed == frozen["result"], (args, keywords)
