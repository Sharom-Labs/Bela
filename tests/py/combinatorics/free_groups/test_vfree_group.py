"""Native vfree_group: actual publication and exact source callback order."""

import importlib
import inspect

import pytest


def owner(lib):
    return importlib.import_module(f"{lib}.combinatorics.free_groups")


def outcome(fn, *args, **kwargs):
    try:
        return repr(fn(*args, **kwargs))
    except Exception as exc:  # noqa: BLE001 -- differential public exceptions
        return type(exc).__name__, str(exc)


def test_signature():
    fn = owner("sympy_bela").vfree_group
    assert str(inspect.signature(fn)) == str(
        inspect.signature(owner("sympy").vfree_group)
    )


@pytest.mark.parametrize("text", ["d15_a", "d15_a,d15_b", "d15_g:3", "", "d15_a,d15_a"])
def test_real_publication_and_canonical_group(text):
    def run(lib):
        mod = owner(lib)
        expected = mod.FreeGroup(text)
        names = [str(s) for s in expected.symbols]
        saved = {name: globals()[name] for name in names if name in globals()}
        try:
            for name in names:
                globals()[name] = "replaced"
            group = mod.vfree_group(text)
            assert group is expected
            assert group is mod.vfree_group(text)
            assert all(
                globals()[name] == gen for name, gen in zip(names, group.generators)
            )
            return repr(group), tuple(repr(globals()[name]) for name in names)
        finally:
            for name in names:
                globals().pop(name, None)
            globals().update(saved)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "value", [None, False, True, 0, 1, 0.5, [], (), {}, [1], [None]]
)
def test_raw_input(value, monkeypatch):
    for lib in ["sympy_bela", "sympy"]:
        with monkeypatch.context() as patch:
            patch.setattr(owner(lib), "pollute", lambda *args: None)
            if lib == "sympy_bela":
                actual = outcome(owner(lib).vfree_group, value)
            else:
                expected = outcome(owner(lib).vfree_group, value)
    assert actual == expected


def test_real_pollute_keeps_the_caller_globals_not_locals():
    name = "d15_caller_global"

    def run(lib):
        mod = owner(lib)
        local_marker = object()
        d15_caller_global = local_marker
        try:
            result = mod.vfree_group(name)
            assert d15_caller_global is local_marker
            assert globals()[name] == result.generators[0]
            return repr(result)
        finally:
            globals().pop(name, None)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), ([1, 2], {}), ([1], {"symbols": 2}), ([], {"bad": 1})]
)
def test_binding(args, kwargs):
    assert outcome(owner("sympy_bela").vfree_group, *args, **kwargs) == outcome(
        owner("sympy").vfree_group, *args, **kwargs
    )
