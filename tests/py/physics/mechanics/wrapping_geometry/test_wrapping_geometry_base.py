"""Live SymPy parity for the general abstract wrapping-geometry interface."""

import copy
import importlib
import pickle
from abc import update_abstractmethods

import pytest


def base(lib):
    return importlib.import_module(
        f"{lib}.physics.mechanics.wrapping_geometry"
    ).WrappingGeometryBase


def outcome(call):
    try:
        return ("ok", call())
    except (TypeError, AttributeError) as e:
        return (type(e).__name__, e.args)


@pytest.mark.parametrize("value", [None, 42, True, "text", [], {}, (1,)])
def test_unbound_primitive_methods(value):
    for method, args in (
        ("point_on_surface", (value, {"mutable": []})),
        ("geodesic_length", (value, None, [1])),
        ("geodesic_end_vectors", (value, None, [1])),
        ("__repr__", (value,)),
    ):
        assert outcome(
            lambda method=method, args=args: getattr(base("sympy_bela"), method)(*args)
        ) == outcome(
            lambda method=method, args=args: getattr(base("sympy"), method)(*args)
        )
    assert base("sympy_bela").point.fget(value) is base("sympy").point.fget(value) is None


def test_abstract_allocation_signature_errors():
    for call in (
        lambda C: C(),
        lambda C: C(1),
        lambda C: object.__new__(C),
        lambda C: C.point_on_surface(),
        lambda C: C.point_on_surface(None, 1, 2),
        lambda C: C.geodesic_length(None, 1),
        lambda C: C.geodesic_end_vectors(None, 1, 2, 3),
        lambda C: C.__repr__(self=None, extra=1),
    ):
        assert outcome(lambda call=call: call(base("sympy_bela"))) == outcome(
            lambda call=call: call(base("sympy"))
        )


def concrete(lib):
    B = base(lib)
    return type(
        "ConcreteGeometry",
        (B,),
        {
            "point": property(lambda self: self.origin),
            "point_on_surface": lambda self, p: p is self.origin,
            "geodesic_length": lambda self, a, b: self.length,
            "geodesic_end_vectors": lambda self, a, b: self.ends,
        },
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_state_alias_copy_and_live_abstractness(lib):
    B, C = base(lib), concrete(lib)
    assert B.__abstractmethods__ == frozenset(
        {"point", "point_on_surface", "geodesic_length", "geodesic_end_vectors"}
    )
    x = C()
    x.origin = []
    x.alias = x.origin
    assert repr(x) == "ConcreteGeometry()"
    assert x.point_on_surface(x.origin)
    shallow, deep = copy.copy(x), copy.deepcopy(x)
    assert shallow.origin is x.origin
    assert deep.origin is deep.alias and deep.origin is not x.origin
    assert x.point is x.origin
    C.point_on_surface = B.point_on_surface
    update_abstractmethods(C)
    with pytest.raises(TypeError):
        C()
    assert x.point_on_surface(None) is None
    assert B.geodesic_length(x, None, None) is None
    assert B.geodesic_end_vectors(x, None, None) is None


@pytest.mark.parametrize("protocol", range(6))
@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_cyclic_pickle(lib, protocol):
    C = concrete(lib)
    C.__module__ = __name__
    globals()["ConcreteGeometry"] = C
    x = C()
    x.origin = []
    x.alias = x.origin
    x.origin.append(x)
    y = pickle.loads(pickle.dumps(x, protocol))
    assert type(y) is C and y.origin is y.alias and y.origin[0] is y
