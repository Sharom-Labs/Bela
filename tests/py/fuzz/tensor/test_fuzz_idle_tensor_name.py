"""Tensor name projections read the stored object's name, never its printout."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def module(request):
    return import_compat(request.param)


@pytest.mark.parametrize("source", ["L ** Rational(1, 3)", "L + 1", "0"])
@pytest.mark.parametrize("field", ["name", "dummy_name"])
def test_non_named_tensor_type_field_is_not_stringified(module, source, field):
    tensor = importlib.import_module(f"{module.__name__}.tensor.tensor")
    L = module.Symbol("L")
    bad = module.sympify(source)
    typ = tensor.TensorIndexType(
        bad if field == "name" else L, bad if field == "dummy_name" else L, 3
    )
    assert typ.args[0 if field == "name" else 1] == bad
    with pytest.raises(AttributeError, match="has no attribute 'name'"):
        getattr(typ, field)
    if field == "name":
        other = tensor.TensorIndexType("M", dim=3)
        with pytest.raises(AttributeError, match="has no attribute 'name'"):
            typ.__lt__(other)
        with pytest.raises(AttributeError, match="has no attribute 'name'"):
            other.__lt__(typ)


@pytest.mark.parametrize("kind", ["str", "symbol", "dummy", "named_object"])
def test_named_tensor_type_fields_keep_their_name_semantics(module, kind):
    tensor = importlib.import_module(f"{module.__name__}.tensor.tensor")
    name = {
        "str": lambda: "L",
        "symbol": lambda: module.Symbol("L", real=True),
        "dummy": lambda: module.Dummy("L"),
        "named_object": lambda: tensor.TensorIndexType("L", dim=2),
    }[kind]()
    typ = tensor.TensorIndexType(name, name, 3)
    assert typ.name == "L"
    assert typ.dummy_name == "L"
    assert typ.__lt__(tensor.TensorIndexType("M", dim=3)) is True
    assert tensor.TensorHead("A", [typ]).name == "A"
    assert tensor.TensorIndex("i", typ).name == "i"
