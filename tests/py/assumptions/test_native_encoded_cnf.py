"""Numbered clause state, aliasing and source callback order."""

import importlib
import inspect
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "name",
    [
        "__init__",
        "from_cnf",
        "encode",
        "encode_arg",
        "add_from_cnf",
        "add_prop",
        "copy",
    ],
)
def test_metadata(name):
    expected = getattr(
        importlib.import_module("sympy.assumptions.cnf").EncodedCNF, name
    )
    actual = getattr(importlib.import_module("sympy_bela.sympy.assumptions.cnf").EncodedCNF, name)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))
    assert inspect.cleandoc(actual.__doc__ or "") == inspect.cleandoc(
        expected.__doc__ or ""
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_ordered_predicates_complete_state_and_copy(lib):
    module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
    x, y, z = lib.symbols("x y z")

    class CNF:
        clauses = ((module.Literal(x), module.Literal(y, True)),)

        def all_predicates(self):
            return [y, x]

    instance = module.EncodedCNF()
    old = instance.data
    assert instance.from_cnf(CNF()) is None
    assert instance.symbols == [y, x]
    assert instance.encoding == {y: 1, x: 2}
    assert instance.data == [{2, -1}]
    assert instance.data is not old and old == []
    alias = instance.data
    assert instance.add_from_cnf(CNF()) is None
    assert instance.data is alias and instance.data == [{2, -1}, {2, -1}]
    clone = instance.copy()
    assert type(clone) is module.EncodedCNF
    assert clone.data == instance.data and clone.data is not instance.data
    assert all(a is not b for a, b in zip(clone.data, instance.data))
    assert (
        clone.encoding == instance.encoding and clone.encoding is not instance.encoding
    )
    assert clone.symbols == instance.symbols and clone.symbols is not instance.symbols
    assert instance.encode_arg(module.Literal(z)) == 3
    assert instance.encode_arg(module.Literal(z, True)) == -3
    assert instance.symbols == [y, x, z]
    assert instance.encoding == {y: 1, x: 2, z: 3}
    assert instance.encode(
        [module.Literal(lib.false), module.Literal(lib.false, True)]
    ) == {0}
    assert lib.false not in instance.encoding


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_nested_fixture_keeps_the_actual_set(lib, monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[3] / "just"))
    arguments = importlib.import_module("_capi_native_tests.arguments")
    kinds = importlib.import_module("_native_case_types")
    home = "sympy.assumptions.cnf."
    fixture = kinds.ST(
        "EncodedCNF.encode",
        kinds.OB(home + "EncodedCNF"),
        [
            kinds.OB(home + "Literal", kinds.E("x")),
            kinds.OB(home + "Literal", kinds.E("y"), True),
        ],
    )
    value = arguments.sympy_arg(lib, fixture)
    assert type(value) is set and value == {1, -2}
