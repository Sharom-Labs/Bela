"""`to_NNF` and the NNF objects against SymPy, Python and C adapters."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela import _sympy_bela


@pytest.mark.parametrize(
    "source", ["Implies(x, y)", "~(x & y)", "Eq(x, y)", "Equivalent(x, y)"]
)
def test_conversion_and_native_c_match_reference(source):
    results = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
        expression = lib.sympify(source)
        result = module.to_NNF(expression)
        results.append(str(result))
        if lib is sympy_bela:
            assert str(_sympy_bela._native_call_as_c("to_NNF", (expression,), {})) == str(
                result
            )
    assert results[0] == results[1]


def test_explicit_composite_map_and_default_atomic_policy():
    values = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
        x = lib.Symbol("x")
        mapping = {lib.Q.nonpositive: lib.Q.negative | lib.Q.zero}
        values.append(str(module.to_NNF(lib.Q.nonpositive(x), mapping)))
        assert (
            str(module.to_NNF(lib.Q.integer(x), {})) == "Literal(Q.integer(x), False)"
        )
        if lib is sympy_bela:
            assert (
                str(module.to_NNF(lib.Q.integer(x))) == "Literal(Q.integer(x), False)"
            )
            assert (
                str(
                    _sympy_bela._native_call_as_c(
                        "to_NNF", (lib.Q.nonpositive(x), mapping), {}
                    )
                )
                == values[-1]
            )
    assert values[0] == values[1]


@pytest.mark.parametrize("kind", ["AND", "OR"])
def test_nnf_object_protocol_and_subclasses(kind):
    results = []
    for lib in (sympy, sympy_bela):
        module = importlib.import_module(f"{lib.__name__}.assumptions.cnf")
        cls = getattr(module, kind)
        first, second = module.Literal(lib.Q.zero), module.Literal(lib.Q.negative)
        obj = cls(first, second)
        same = cls(second, first)
        assert obj == same
        assert hash(obj) == hash(same)
        assert obj._args == (first, second)
        assert obj.args == [second, first]
        x = lib.Symbol("x")
        applied = obj.rcall(x)
        assert obj._args == (first, second)
        assert module.Literal(obj) is obj
        assert module.Literal(obj, True) == ~obj

        class Derived(cls):
            pass

        derived = Derived(first, second).rcall(x)
        assert type(derived) is Derived
        results.append((str(obj), str(~obj), str(applied), str(derived)))
        if lib is sympy_bela:
            assert _sympy_bela._native_call_as_c(f"{kind}.__eq__", (obj, same), {}) is True
            assert _sympy_bela._native_call_as_c(f"{kind}.__str__", (obj,), {}) == str(obj)
            assert _sympy_bela._native_call_as_c(f"{kind}.__hash__", (obj,), {}) == hash(obj)
    assert results[0] == results[1]
