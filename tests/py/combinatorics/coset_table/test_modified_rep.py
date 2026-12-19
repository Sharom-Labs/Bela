"""Modified representative delegation and native coset path/word mutations."""

import importlib
import inspect

import pytest


def owner(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table")


def method(lib):
    return owner(lib).CosetTable.modified_rep


def outcome(fn, *args, **kwargs):
    try:
        return repr(fn(*args, **kwargs))
    except Exception as exc:  # noqa: BLE001 -- differential public errors
        return type(exc).__name__, str(exc)


def test_signature():
    assert str(inspect.signature(method("sympy_bela"))) == str(
        inspect.signature(method("sympy"))
    )


def table(lib, merges):
    free = importlib.import_module(f"{lib}.combinatorics.free_groups")
    fp = importlib.import_module(f"{lib}.combinatorics.fp_groups")
    group, x = free.free_group("x")
    result = owner(lib).CosetTable(fp.FpGroup(group, [x**3]), [x])
    result.modified_define(0, x)
    result.modified_define(1, x)
    result.modified_define(2, x)
    # Native and source own the same subgroup words. Supply a valid parent
    # forest explicitly to exercise compression without coincidence deductions.
    result.p = [[0, 1, 2, 3], [0, 1, 1, 2], [0, 0, 1, 2]][merges]
    return result


def snapshot(value):
    return (
        value.p,
        sorted((k, str(w)) for k, w in value.p_p.items()),
        [[None if w is None else str(w) for w in row] for row in value.P],
    )


@pytest.mark.parametrize("merges", [0, 1, 2])
@pytest.mark.parametrize("k", [0, 1, 2, 3])
@pytest.mark.parametrize("native", [False, True])
def test_actual_coset_and_subgroup_words(merges, k, native):
    def run(lib):
        value = table(lib, merges)
        if native and lib == "sympy_bela":
            from sympy_bela import _sympy_bela

            result = _sympy_bela._native_call_as_c(
                "CosetTable.modified_rep", (value, k), {}
            )
        else:
            result = value.modified_rep(k)
        assert result is None
        return snapshot(value)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", [None, 1, [], {}, "raw"])
def test_invalid_receivers(value):
    assert outcome(method("sympy_bela"), value, 0) == outcome(method("sympy"), value, 0)


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([None, 1, 2], {}),
        ([None, 1], {"k": 2}),
        ([], {"bad": 1}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(method("sympy_bela"), *args, **kwargs) == outcome(
        method("sympy"), *args, **kwargs
    )
