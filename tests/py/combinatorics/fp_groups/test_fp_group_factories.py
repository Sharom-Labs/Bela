"""Preserve the method-valued convenience-factory quirks of SymPy 1.14."""

import importlib
import inspect

import pytest

NAMES = ["fp_group", "xfp_group"]


def module(lib):
    return importlib.import_module(f"{lib}.combinatorics.fp_groups")


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- exact public errors
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", NAMES)
def test_signature(name):
    assert str(inspect.signature(getattr(module("sympy_bela"), name))) == str(
        inspect.signature(getattr(module("sympy"), name))
    )


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("rank", [0, 1, 2])
@pytest.mark.parametrize("relators", ["default", "list", "tuple"])
def test_real_group_method_value_behavior(name, rank, relators):
    def run(lib):
        group = importlib.import_module(f"{lib}.combinatorics.free_groups").free_group(
            ",".join(["x", "y"][:rank])
        )[0]
        kwargs = (
            {}
            if relators == "default"
            else {"relators": [] if relators == "list" else ()}
        )
        result = outcome(getattr(module(lib), name), group, **kwargs)
        if name == "fp_group":
            assert result == ("TypeError", "'method' object is not iterable")
            return result
        status, (fp, bound) = result
        assert status == "ok" and inspect.ismethod(bound)
        assert bound.__self__ is fp
        assert bound.__func__ is type(fp)._generators
        assert fp.free_group is group
        assert bound() is fp.generators
        if relators != "default":
            assert fp.relators is kwargs["relators"]
        return str(fp), bound.__name__, [str(g) for g in bound()]

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("value", [None, 1, [], {}, "raw"])
def test_invalid_groups(name, value):
    assert outcome(getattr(module("sympy_bela"), name), value) == outcome(
        getattr(module("sympy"), name), value
    )


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([None, None, None], {}),
        ([], {"unknown": None}),
        ([None], {"fr_grp": None}),
        ([None, None], {"relators": None}),
    ],
)
def test_binding(name, args, kwargs):
    assert outcome(getattr(module("sympy_bela"), name), *args, **kwargs) == outcome(
        getattr(module("sympy"), name), *args, **kwargs
    )
