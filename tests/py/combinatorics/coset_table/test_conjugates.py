"""Source-ordered relator callbacks, union copies and alphabet partitioning."""

import importlib
import inspect

import pytest


def module(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table")


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public errors
        return type(exc).__name__, str(exc)


def test_signature():
    assert str(inspect.signature(module("sympy_bela").CosetTable.conjugates)) == str(
        inspect.signature(module("sympy").CosetTable.conjugates)
    )


@pytest.mark.parametrize(
    "case",
    [
        [],
        ["x"],
        ["x*y"],
        ["x**2*y"],
        ["x*y*x**-1*y**-1"],
        ["x*y", "x*y"],
        ["x", "y"],
        ["identity"],
    ],
)
def test_actual_free_words(case):
    def run(lib):
        free, x, y = importlib.import_module(
            f"{lib}.combinatorics.free_groups"
        ).free_group("x,y")
        fp = importlib.import_module(f"{lib}.combinatorics.fp_groups").FpGroup(free, [])
        table = module(lib).CosetTable(fp, [])
        relators = [
            free.identity if value == "identity" else eval(value, {"x": x, "y": y})
            for value in case
        ]
        result = outcome(table.conjugates, relators)
        if result[0] != "ok":
            return result
        assert all(type(group) is set for group in result[1])
        return [set(map(str, group)) for group in result[1]]

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("relators", [None, 1, [None], [1], [[]]])
def test_invalid_relators(relators):
    class Receiver:
        A = ()

    assert outcome(
        module("sympy_bela").CosetTable.conjugates, Receiver(), relators
    ) == outcome(module("sympy").CosetTable.conjugates, Receiver(), relators)


@pytest.mark.parametrize("receiver", [None, 1, [], {}, "raw"])
def test_invalid_receiver(receiver):
    assert outcome(module("sympy_bela").CosetTable.conjugates, receiver, []) == outcome(
        module("sympy").CosetTable.conjugates, receiver, []
    )


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([None, None, None], {}),
        ([], {"unknown": 0}),
        ([None, []], {"R": []}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(module("sympy_bela").CosetTable.conjugates, *args, **kwargs) == outcome(
        module("sympy").CosetTable.conjugates, *args, **kwargs
    )
