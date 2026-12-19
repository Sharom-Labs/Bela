"""Source constructor/list protocol and the native coset copy's state boundary."""

import importlib
import inspect

import pytest


def module(lib):
    return importlib.import_module(f"{lib}.combinatorics.coset_table")


def method(lib):
    return module(lib).CosetTable.copy


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public errors
        return type(exc).__name__, str(exc)


def test_signature():
    assert str(inspect.signature(method("sympy_bela"))) == str(
        inspect.signature(method("sympy"))
    )


def make_table(lib, extra):
    free = importlib.import_module(f"{lib}.combinatorics.free_groups")
    fp = importlib.import_module(f"{lib}.combinatorics.fp_groups")
    group, x = free.free_group("x")
    value = module(lib).CosetTable(fp.FpGroup(group, [x**3]), [x], max_cosets=9)
    value.modified_define(0, x)
    value.modified_define(1, x)
    value.deduction_stack = [(0, x), (1, x**-1)]
    if extra:
        value.extra = ["must not be copied"]
        value.max_stack_size = 7
    return value


def snapshot(value):
    return (
        value.table,
        value.p,
        [(i, str(w)) for i, w in value.deduction_stack],
        value.P,
        {i: str(w) for i, w in value.p_p.items()},
        value.coset_table_limit,
        value.max_stack_size,
    )


@pytest.mark.parametrize("extra", [False, True])
def test_actual_source_copy_and_isolation(extra):
    def run(lib):
        original = make_table(lib, extra)
        copied = original.copy()
        assert copied is not original
        assert (
            copied.fp_group is original.fp_group
            and copied.subgroup is original.subgroup
        )
        assert not hasattr(copied, "extra")
        before = snapshot(copied)
        original.table = [[None, None]] * 3
        original.p = [0, 0, 1]
        original.deduction_stack = []
        assert snapshot(copied) == before
        return before

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("limit", [4, 16])
def test_subclass_and_class_defaults(monkeypatch, limit):
    def run(lib):
        owner = module(lib)
        original = make_table(lib, False)
        calls = []

        class Subclass(owner.CosetTable):
            def __init__(self, group, subgroup):
                calls.append("init")
                super().__init__(group, subgroup)

        original.__class__ = Subclass
        monkeypatch.setattr(owner.CosetTable, "coset_table_max_limit", limit)
        result = original.copy()
        assert type(result) is Subclass
        return calls, result.coset_table_limit

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", [None, 1, [], {}, "raw"])
def test_invalid_receivers(value):
    assert outcome(method("sympy_bela"), value) == outcome(method("sympy"), value)


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([None, 1], {}), ([None], {"unexpected": 1})]
)
def test_binding(args, kwargs):
    assert outcome(method("sympy_bela"), *args, **kwargs) == outcome(
        method("sympy"), *args, **kwargs
    )
