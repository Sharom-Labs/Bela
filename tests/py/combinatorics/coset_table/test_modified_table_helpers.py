"""Python-dialect table helpers: exact delegation and real Rust-owned mutations."""

import importlib
import inspect
from collections import deque

import pytest

# name, delegated method, argument names, positional indices, keyword indices
SPECS = [
    ("modified_define", "define", ("alpha", "x"), (0, 1), (("modified", True),)),
    (
        "modified_scan",
        "scan",
        ("alpha", "w", "y"),
        (0, 1),
        (("y", 2), ("fill", False), ("modified", True)),
    ),
    (
        "modified_scan_and_fill",
        "modified_scan",
        ("alpha", "w", "y"),
        (0, 1, 2),
        (("fill", True),),
    ),
    (
        "modified_merge",
        "merge",
        ("k", "lamda", "w", "q"),
        (0, 1, 3),
        (("w", 2), ("modified", True)),
    ),
    (
        "modified_coincidence",
        "coincidence",
        ("alpha", "beta", "w"),
        (0, 1),
        (("w", 2), ("modified", True)),
    ),
]


def owner(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table").CosetTable


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("spec", SPECS, ids=lambda spec: spec[0])
def test_signatures(spec):
    name = spec[0]
    actual, expected = getattr(owner("sympy_bela"), name), getattr(owner("sympy"), name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


def setup(lib):
    group, x, y = importlib.import_module(
        f"{lib}.combinatorics.free_groups"
    ).free_group("x,y")
    fp = importlib.import_module(f"{lib}.combinatorics.fp_groups").FpGroup(group, [])
    table = owner(lib)(fp, [], max_cosets=9)
    table.modified_define(0, x)
    table.modified_define(1, y)
    return table, x, y


def snapshot(table):
    return (
        table.table,
        table.p,
        {k: str(w) for k, w in table.p_p.items()},
        [[None if w is None else str(w) for w in row] for row in table.P],
        [(i, str(w)) for i, w in table.deduction_stack],
    )


@pytest.mark.parametrize(
    "name", [spec[0] for spec in SPECS] + ["scan_fill_true", "scan_no_change"]
)
def test_actual_owned_table_mutations(name):
    def run(lib):
        table, _, y = setup(lib)
        identity = table._grp.identity
        q = deque()
        if name == "modified_define":
            result = table.modified_define(0, y)
        elif name == "modified_scan":
            result = table.modified_scan(1, y, identity)
        elif name == "scan_fill_true":
            result = table.modified_scan(0, y, identity, fill=True)
        elif name == "scan_no_change":
            result = table.modified_scan(0, y, identity)
        elif name == "modified_scan_and_fill":
            result = table.modified_scan_and_fill(0, y, identity)
        elif name == "modified_merge":
            result = table.modified_merge(1, 2, identity, q)
        else:
            result = table.modified_coincidence(1, 2, identity)
        assert result is None
        return snapshot(table), list(q)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("spec", SPECS, ids=lambda spec: spec[0])
@pytest.mark.parametrize("value", [None, 1, [], {}, "raw"])
def test_invalid_receivers(spec, value):
    name, _, argnames, _, _ = spec
    args = [None] * len(argnames)
    assert outcome(getattr(owner("sympy_bela"), name), value, *args) == outcome(
        getattr(owner("sympy"), name), value, *args
    )


@pytest.mark.parametrize("spec", SPECS, ids=lambda spec: spec[0])
@pytest.mark.parametrize(
    "case", ["missing-self", "missing-arguments", "extra", "unexpected", "duplicate"]
)
def test_binding(spec, case):
    name, _, argnames, _, _ = spec
    args = [None] * (len(argnames) + 1)
    kwargs = {}
    if case == "missing-self":
        args = []
    elif case == "missing-arguments":
        args = [None]
    elif case == "extra":
        args += [None, None]
    elif case == "unexpected":
        kwargs = {"unexpected": None}
    else:
        kwargs = {argnames[0]: None}
    assert outcome(getattr(owner("sympy_bela"), name), *args, **kwargs) == outcome(
        getattr(owner("sympy"), name), *args, **kwargs
    )
