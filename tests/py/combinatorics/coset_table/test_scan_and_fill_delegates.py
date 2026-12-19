"""Exact live delegation for fill scanning and modified enumeration."""

import importlib
import inspect

import pytest


def module(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table")


def target(lib, name):
    mod = module(lib)
    return (
        mod.CosetTable.scan_and_fill
        if name == "scan_and_fill"
        else mod.modified_coset_enumeration_r
    )


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", ["scan_and_fill", "modified_coset_enumeration_r"])
def test_signature(name):
    assert str(inspect.signature(target("sympy_bela", name))) == str(
        inspect.signature(target("sympy", name))
    )


@pytest.mark.parametrize("operation", ["scan", "modified_enum"])
def test_real_owned_table_mutations(operation):
    def run(lib):
        mod = module(lib)
        free, x, y = importlib.import_module(
            f"{lib}.combinatorics.free_groups"
        ).free_group("x,y")
        fp = importlib.import_module(f"{lib}.combinatorics.fp_groups").FpGroup(
            free, [x**3, y**3, x**-1 * y**-1 * x * y]
        )
        if operation == "scan":
            table = mod.CosetTable(fp, [x])
            assert table.scan_and_fill(0, x) is None
        else:
            table = mod.modified_coset_enumeration_r(fp, [x])
        return (
            table.table,
            table.p,
            {k: str(w) for k, w in table.p_p.items()},
            [[None if w is None else str(w) for w in row] for row in table.P],
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("receiver", [None, 1, [], {}, "raw"])
def test_invalid_scan_receiver(receiver):
    assert outcome(target("sympy_bela", "scan_and_fill"), receiver, None, None) == outcome(
        target("sympy", "scan_and_fill"), receiver, None, None
    )


@pytest.mark.parametrize("name", ["scan_and_fill", "modified_coset_enumeration_r"])
@pytest.mark.parametrize("case", ["missing", "few", "extra", "unknown", "duplicate"])
def test_binding(name, case):
    count = 3 if name == "scan_and_fill" else 5
    args = [None] * count
    kwargs = {}
    if case == "missing":
        args = []
    elif case == "few":
        args = [None]
    elif case == "extra":
        args += [None]
    elif case == "unknown":
        kwargs = {"unknown": None}
    else:
        kwargs = {"word" if name == "scan_and_fill" else "Y": None}
    assert outcome(target("sympy_bela", name), *args, **kwargs) == outcome(
        target("sympy", name), *args, **kwargs
    )
