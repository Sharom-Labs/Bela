"""Activation dynamics (``ActivationBase`` and ``ZerothOrderActivation``)
against SymPy: constructors, properties, errors, signatures, copy and pickle."""

import copy
import importlib
import inspect
import pickle
from abc import update_abstractmethods
from types import SimpleNamespace

import pytest
from compat_imports import import_compat

ABSTRACT_PROPERTIES = (
    "order",
    "state_vars",
    "x",
    "input_vars",
    "r",
    "constants",
    "p",
    "M",
    "F",
)


def module(lib):
    return importlib.import_module(f"{lib}.physics.biomechanics.activation")


def concrete(lib):
    B = module(lib).ActivationBase
    return type(
        "ConcreteActivation",
        (B,),
        {
            **{name: property(lambda self: None) for name in ABSTRACT_PROPERTIES},
            "with_defaults": classmethod(lambda cls, name: cls(name)),
            "rhs": lambda self: None,
        },
    )


def outcome(call):
    try:
        return ("ok", call())
    except (TypeError, ValueError, AttributeError) as e:
        return (type(e).__name__, e.args)


@pytest.mark.parametrize("name", ["example", 42, None, "", "a b", "x:y"])
def test_constructor_and_symbols(name):
    def run(lib):
        C = concrete(lib)
        obj = C(name)
        return (
            obj.name,
            str(obj.e),
            str(obj.a),
            repr(obj),
            obj.e is obj.excitation,
            obj.a is obj.activation,
        )

    assert outcome(lambda: run("sympy_bela")) == outcome(lambda: run("sympy"))


def test_abstract_metadata_errors():
    for call in (
        lambda B: B("x"),
        lambda B: object.__new__(B),
        lambda B: B.__init__(),
        lambda B: B.__init__(None, "x"),
        lambda B: B.with_defaults(),
        lambda B: B.with_defaults("x", "y"),
        lambda B: B.rhs(None, 1),
        lambda B: B.__eq__(None, None),
        lambda B: B.__repr__(None),
    ):
        assert outcome(
            lambda call=call: call(module("sympy_bela").ActivationBase)
        ) == outcome(lambda call=call: call(module("sympy").ActivationBase))
    for lib in ("sympy_bela", "sympy"):
        B = module(lib).ActivationBase
        assert B.__abstractmethods__ == frozenset(
            (*ABSTRACT_PROPERTIES, "rhs", "with_defaults")
        )
        assert B.with_defaults("x") is B.rhs(None) is None
        for name in ABSTRACT_PROPERTIES:
            assert getattr(B, name).fget(None) is None


@pytest.mark.parametrize("lib", ["sympy_bela", "sympy"])
def test_aliases_copy_equality_and_hash(lib):
    B, C = module(lib).ActivationBase, concrete(lib)
    obj = C("x")
    assert obj == C("x") and obj != C("y")
    assert B.__eq__(obj, None) is False
    with pytest.raises(TypeError):
        hash(obj)
    with pytest.raises(AttributeError):
        obj.name = "changed"
    obj.extra = []
    obj.alias = obj.extra
    shallow, deep = copy.copy(obj), copy.deepcopy(obj)
    assert shallow.extra is obj.extra
    assert deep.extra is deep.alias and deep.extra is not obj.extra
    C.rhs = B.rhs
    update_abstractmethods(C)
    with pytest.raises(TypeError):
        C("x")


@pytest.mark.parametrize("lib", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("protocol", range(6))
def test_cyclic_pickle(lib, protocol):
    C = concrete(lib)
    C.__module__ = __name__
    globals()["ConcreteActivation"] = C
    obj = C("x")
    obj.extra = [obj]
    obj.alias = obj.extra
    if protocol < 2:
        with pytest.raises(
            NotImplementedError,
            match="Only pickle protocol 2 or higher is supported by SymPy",
        ):
            pickle.dumps(obj, protocol)
        return
    clone = pickle.loads(pickle.dumps(obj, protocol))
    assert type(clone) is C and clone.extra is clone.alias and clone.extra[0] is clone
    assert clone == obj and str(clone.e) == str(obj.e)


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_zeroth_order_properties_and_aliases(root):
    lib = import_compat(root)
    cls = module(root).ZerothOrderActivation
    obj = cls.with_defaults("m")
    assert obj.order == 0
    assert obj.a is obj.e and obj.activation is obj.excitation
    assert str(obj.e) == "e_m(t)"
    assert obj.input_vars == obj.r == lib.Matrix([obj.e])
    for name in ("state_vars", "x", "constants", "p", "F"):
        first, second = getattr(obj, name), getattr(obj, name)
        assert type(first) is type(lib.zeros(0, 1))
        assert first.shape == (0, 1) and first == second and first is not second
    assert obj.M.shape == (0, 0)
    first, second = obj.rhs(), obj.rhs()
    assert first.shape == (0, 1) and first == second and first is not second
    assert cls.rhs(None).shape == (0, 1)
    assert type(obj).with_defaults is not None
    with pytest.raises(TypeError):
        hash(obj)


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_zeroth_order_copy_pickle(root, protocol):
    cls = module(root).ZerothOrderActivation
    obj = cls("m")
    assert copy.copy(obj) == obj
    assert copy.deepcopy(obj) == obj
    assert copy.copy(obj).e is obj.e
    if protocol < 2:
        with pytest.raises(
            NotImplementedError, match="Only pickle protocol 2 or higher"
        ):
            pickle.dumps(obj, protocol)
    else:
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert restored == obj and restored.a is restored.e
        assert repr(restored) == "ZerothOrderActivation('m')"


def zeroth_order_call(root, method, args, kwargs):
    try:
        return getattr(module(root).ZerothOrderActivation, method)(*args, **kwargs)
    except (TypeError, ValueError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


@pytest.mark.parametrize(
    "args,kwargs", [([], {}), (["x", "y"], {}), ([], {"unexpected": 1})]
)
@pytest.mark.parametrize("method", ["with_defaults", "rhs"])
def test_zeroth_order_binding_errors(method, args, kwargs):
    assert zeroth_order_call("sympy_bela", method, args, kwargs) == zeroth_order_call(
        "sympy", method, args, kwargs
    )


def test_zeroth_order_signatures():
    actual, expected = (
        module("sympy_bela").ZerothOrderActivation,
        module("sympy").ZerothOrderActivation,
    )
    for name in ("with_defaults", "rhs", "__init__"):
        assert str(inspect.signature(getattr(actual, name))) == str(
            inspect.signature(getattr(expected, name))
        )
    assert actual.rhs(SimpleNamespace()).shape == (0, 1)
