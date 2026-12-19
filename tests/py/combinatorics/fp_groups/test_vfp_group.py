"""Preserve vfp_group's erroneous free group, and live binding behavior."""

import importlib
import inspect

import pytest


def owner(lib):
    return importlib.import_module(f"{lib}.combinatorics.fp_groups")


def outcome(fn, *args, **kwargs):
    try:
        return repr(fn(*args, **kwargs))
    except Exception as exc:  # noqa: BLE001 -- differential public exceptions
        return type(exc).__name__, str(exc), getattr(exc, "name", None)


def test_signature():
    fn = owner("sympy_bela").vfp_group
    assert str(inspect.signature(fn)) == str(
        inspect.signature(owner("sympy").vfp_group)
    )


@pytest.mark.parametrize("first", [None, 1, "ignored", [], {}, True])
@pytest.mark.parametrize("second", [None, [], 1])
def test_function_is_not_a_free_group(first, second):
    assert outcome(owner("sympy_bela").vfp_group, first, second) == outcome(
        owner("sympy").vfp_group, first, second
    )


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([1, 2, 3], {}),
        ([1, 2], {"fr_grpm": 3}),
        ([], {"bad": 1}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(owner("sympy_bela").vfp_group, *args, **kwargs) == outcome(
        owner("sympy").vfp_group, *args, **kwargs
    )
