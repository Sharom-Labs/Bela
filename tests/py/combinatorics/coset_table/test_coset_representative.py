"""Live traversal, exact lookup order, and recursive coset representatives."""

import importlib
import inspect

import pytest


def owner(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table").CosetTable


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public exceptions
        return type(exc).__name__, str(exc)


def test_signature():
    assert str(inspect.signature(owner("sympy_bela").coset_representative)) == str(
        inspect.signature(owner("sympy").coset_representative)
    )


@pytest.mark.parametrize("rank", [0, 1, 2])
@pytest.mark.parametrize("coset", [0, 1, -1, None, False, True, "raw"])
def test_owned_tables_and_invalid_indices(rank, coset):
    def run(lib):
        free = importlib.import_module(f"{lib}.combinatorics.free_groups").free_group(
            ",".join(["x", "y"][:rank])
        )[0]
        fp = importlib.import_module(f"{lib}.combinatorics.fp_groups").FpGroup(free, [])
        table = owner(lib)(fp, [])
        result = outcome(table.coset_representative, coset)
        return (
            result
            if result[0] != "ok"
            else ("ok", None if result[1] is None else str(result[1]))
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("coset", [0, 1, 2, -1, -2, -3, 3])
def test_real_three_coset_representatives(coset):
    def run(lib):
        free, x, y = importlib.import_module(
            f"{lib}.combinatorics.free_groups"
        ).free_group("x,y")
        fp = importlib.import_module(f"{lib}.combinatorics.fp_groups").FpGroup(
            free, [x**3, y**3, x**-1 * y**-1 * x * y]
        )
        table = owner(lib)(fp, [x])
        table.table = [[0, 0, 1, 2], [1, 1, 2, 0], [2, 2, 0, 1]]
        result = outcome(table.coset_representative, coset)
        return (
            result
            if result[0] != "ok"
            else ("ok", None if result[1] is None else str(result[1]))
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("receiver", [None, 1, [], {}, "raw"])
def test_invalid_receiver(receiver):
    assert outcome(owner("sympy_bela").coset_representative, receiver, 0) == outcome(
        owner("sympy").coset_representative, receiver, 0
    )


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None], {}),
        ([None, 0, 0], {}),
        ([], {"unknown": None}),
        ([None, 0], {"coset": 0}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(owner("sympy_bela").coset_representative, *args, **kwargs) == outcome(
        owner("sympy").coset_representative, *args, **kwargs
    )
