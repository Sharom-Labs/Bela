"""Typed AGCA conversion, live-reference policy and runtime protocols."""

import copy
import importlib
import pickle
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela import _sympy_bela


def outcome(function):
    try:
        value = function()
        if isinstance(value, bool):
            return value
        return (
            str(value),
            type(value).__name__,
            str(value.module),
            str(value.module.ring),
            value.module.rank,
        )
    except _sympy_bela.NativeCallError as error:
        return error.args
    except Exception as error:  # noqa: BLE001 - differential exception contract
        return type(error).__name__, str(error)


@pytest.mark.parametrize("family", ["FreeModule", "SubModule", "QuotientModule"])
@pytest.mark.parametrize(
    "case",
    [
        "vector",
        "zero",
        "float",
        "bool",
        "symbolic_zero",
        "short",
        "long",
        "string",
        "dict",
        "wrong_domain",
        "nonpolynomial",
        "element",
        "wrong_rank",
        "element_wrong_domain",
    ],
)
@pytest.mark.parametrize("contains", [False, True])
def test_live_reference_and_c_values(family, case, contains):
    def run(lib):
        x, y = lib.symbols("x y")
        ring = lib.QQ.old_poly_ring(x)
        free = ring.free_module(2)
        parent = {
            "FreeModule": free,
            "SubModule": free.submodule([x, 0], [0, x]),
            "QuotientModule": free / [[x, 0]],
        }[family]
        value = {
            "vector": [x, 0],
            "zero": 0,
            "float": 0.0,
            "bool": False,
            "symbolic_zero": lib.Integer(0),
            "short": [x],
            "long": [x, 0, 0],
            "string": "ab",
            "dict": {"a": 1},
            "wrong_domain": [y, 0],
            "nonpolynomial": [1 / x, 0],
            "element": free.convert([x, 0]),
            "wrong_rank": ring.free_module(1).convert([x]),
            "element_wrong_domain": lib.QQ.old_poly_ring(y)
            .free_module(2)
            .convert([y, 0]),
        }[case]
        method = "contains" if contains else "convert"
        return outcome(lambda: getattr(parent, method)(value))

    assert run(sympy_bela) == run(sympy)


def test_parent_identity_and_element_identity():
    x = sympy_bela.Symbol("x")
    ring = sympy_bela.QQ.old_poly_ring(x)
    for parent in (
        ring.free_module(2),
        ring.free_module(2).submodule([x, 0]),
        ring.free_module(2) / [[x, 0]],
    ):
        element = parent.convert([x, 0])
        assert element.module is parent
        assert element.module.rank == parent.rank
        assert parent.convert(element) is element
        assert element.module.ring == ring


def test_base_convert_checks_dtype_not_parent():
    for lib in (sympy, sympy_bela):
        module_type = importlib.import_module(
            f"{lib.__name__}.polys.agca.modules"
        ).Module
        x = lib.Symbol("x")
        free = lib.QQ.old_poly_ring(x).free_module(2)
        other = lib.QQ.old_poly_ring(x).free_module(1).convert([x])
        assert module_type.convert(free, other) is other
        with pytest.raises(lib.polys.polyerrors.CoercionFailed) as error:
            module_type.convert(free, [x, 0])
        assert error.value.args == ()


def test_zero_rejection_has_no_fabricated_error_argument():
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        free = lib.QQ.old_poly_ring(x).free_module(2)
        with pytest.raises(Exception) as error:
            free.convert(False)
        assert type(error.value).__name__ == "CoercionFailed"
        assert error.value.args == ()


def test_sequence_repetition_keeps_member_identity():
    mod = importlib.import_module("sympy_bela.sympy.polys.agca.modules")
    item = object()
    result = mod.ModuleElement.mul(None, [item], 3)
    assert len(result) == 3
    assert all(value is item for value in result)
    assert mod.ModuleElement.mul(None, "ab", 3) == "ababab"
    assert mod.ModuleElement.mul(None, (1, 2), -2) == ()


@pytest.fixture(params=["sympy", "sympy_bela"])
def api(request):
    return (
        import_compat(request.param),
        importlib.import_module(request.param + ".polys.agca.modules"),
    )


@pytest.mark.parametrize(
    "name", ["ModuleElement", "FreeModuleElement", "QuotientModuleElement"]
)
def test_constructor_keeps_exact_ordinary_fields(api, name):
    _, m = api
    parent, data = object(), []
    element = getattr(m, name)(parent, data)
    assert element.module is parent and element.data is data
    element.data.append(1)
    assert data == [1]
    shallow = copy.copy(element)
    deep = copy.deepcopy(element)
    restored = pickle.loads(pickle.dumps(element))
    assert shallow.module is parent and shallow.data is data
    assert deep.data == restored.data == [1] and deep.data is not data
    assert type(restored) is type(element)
    element.module, element.data = None, [2]
    assert element.module is None and element.data == [2]
    with pytest.raises(TypeError):
        hash(element)


def test_base_wrapper_uses_raw_data_and_actual_subclass(api):
    lib, m = api
    parent = SimpleNamespace(ring=lib.ZZ)

    class Child(m.ModuleElement):
        pass

    element, other = Child(parent, 6), Child(parent, 2)
    assert type(element + other) is Child
    assert (element + other).data == 8
    assert (element - other).data == 4
    assert (other - element).data == -4
    assert (-element).data == -6
    assert (element * 2).data == (2 * element).data == 12
    assert (element / 2).data == 3.0
    assert element != other and element == Child(parent, 6)
    assert m.ModuleElement(parent, [1]).add([2], [3]) == [2, 3]


def test_wrapper_coercion_catches_only_source_exception(api):
    lib, m = api
    failure = importlib.import_module(lib.__name__ + ".polys.polyerrors").CoercionFailed

    class Parent:
        ring = lib.ZZ
        error = failure

        def convert(self, value):
            raise self.error("caller failure")

    parent = Parent()
    element = m.ModuleElement(parent, 1)
    assert element.__add__(None) is NotImplemented
    assert element.__sub__(None) is NotImplemented
    assert element.__eq__(None) is False
    parent.error = ValueError
    with pytest.raises(ValueError, match="caller failure"):
        element.__add__(None)


def test_quotient_module_lift_round_trip():
    x = sympy_bela.Symbol("x")
    module = (sympy_bela.QQ.old_poly_ring(x) / [x * x + 1]).free_module(2)
    element = module.convert([x, x + 1])
    lifted = module.lift(element)
    assert module.quot.contains(lifted)
    assert module.unlift(lifted) == element
    with pytest.raises(AttributeError, match="has no attribute 'data'"):
        module.lift([1, 0])
