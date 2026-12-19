"""The Source Weyl reducer walks a shrinking list, not a stack reduction."""

import importlib

import pytest


def method(library):
    return importlib.import_module(
        f"{library}.liealgebras.weyl_group"
    ).WeylGroup.delete_doubles


@pytest.mark.parametrize(
    "data",
    [
        "",
        "a",
        "aa",
        "aabb",
        "aabbaa",
        "abbacddc",
        [1, 1, 2, 2],
        (1, 2, 2, 3, 3),
        range(5),
    ],
)
def test_shrinking_list_iteration(data):
    assert method("sympy_bela")(None, data) == method("sympy")(None, data)


def test_repeated_nan_does_not_shortcut_operator_equality():
    nan = float("nan")
    for library in ("sympy", "sympy_bela"):
        result = method(library)(None, [nan, nan])
        assert len(result) == 2
        assert result[0] is result[1] is nan
