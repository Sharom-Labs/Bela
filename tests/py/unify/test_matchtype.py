"""Live matching predicates use operand-valued short-circuit logic."""

# ruff: noqa: B023 -- each differential callback finishes in its loop iteration.

import importlib
import inspect

import pytest


def owner(root):
    return importlib.import_module(root + ".unify.usympy")


def error(function, *args, **kwargs):
    try:
        function(*args, **kwargs)
    except (TypeError, AttributeError, NameError) as exc:
        return type(exc).__name__, str(exc)
    pytest.fail("expected an exception")


def test_metadata_and_captured_identity():
    for root in ("sympy_bela.sympy", "sympy"):
        factory = owner(root).mk_matchtype
        assert str(inspect.signature(factory)) == "(typ)"
        match = factory(object())
        assert match.__name__ == "matchtype"
        assert str(inspect.signature(match)) == "(x)"


@pytest.mark.parametrize("typ", [int, str, object, (int, str), ()])
@pytest.mark.parametrize("value", [1, "x", None, 1.5])
def test_plain_instances(typ, value):
    assert owner("sympy_bela.sympy").mk_matchtype(typ)(value) is owner("sympy").mk_matchtype(typ)(
        value
    )


@pytest.mark.parametrize("typ", [int, str, (int, str), object, ()])
@pytest.mark.parametrize("op", [int, str, float])
def test_compound_operator_subclasses(typ, op):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        module = owner(root)
        node = module.Compound(op, (1, 2))
        observations.append(module.mk_matchtype(typ)(node))
    assert observations[0] is observations[1]


@pytest.mark.parametrize("name", ["Basic", "Symbol", "Add", "Mul"])
def test_symbolic_types_and_compounds(name):
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        lib = importlib.import_module(root)
        module = owner(root)
        typ = getattr(lib, name)
        x = lib.Symbol("x")
        match = module.mk_matchtype(typ)
        observations.append((match(x), match(module.Compound(lib.Add, (x, x)))))
    assert observations[0] == observations[1]


@pytest.mark.parametrize("typ", [None, 1, [], "int"])
def test_invalid_type_is_deferred(typ):
    assert error(owner("sympy_bela.sympy").mk_matchtype(typ), object()) == error(
        owner("sympy").mk_matchtype(typ), object()
    )


def test_metaclass_instance_and_subclass_callbacks():
    observations = []
    for root in ("sympy_bela.sympy", "sympy"):
        events = []

        class Meta(type):
            def __instancecheck__(cls, value):
                events.append("instance")
                return False

            def __subclasscheck__(cls, value):
                events.append(("subclass", value.__name__))
                return True

        class Match(metaclass=Meta):
            pass

        module = owner(root)
        assert module.mk_matchtype(Match)(module.Compound(int, ())) is True
        observations.append(events)
    assert observations[0] == observations[1]


@pytest.mark.parametrize(
    "args,kwargs", [((), {}), ((1, 2), {}), ((1,), {"typ": 2}), ((), {"wrong": 1})]
)
def test_factory_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").mk_matchtype, *args, **kwargs) == error(
        owner("sympy").mk_matchtype, *args, **kwargs
    )


@pytest.mark.parametrize(
    "args,kwargs", [((), {}), ((1, 2), {}), ((1,), {"x": 2}), ((), {"wrong": 1})]
)
def test_rule_binding(args, kwargs):
    assert error(owner("sympy_bela.sympy").mk_matchtype(int), *args, **kwargs) == error(
        owner("sympy").mk_matchtype(int), *args, **kwargs
    )
