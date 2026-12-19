"""Shared default policies and actual Set runtime customization."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela import _sympy_bela

METHODS = [
    "union",
    "intersection",
    "complement",
    "symmetric_difference",
    "is_disjoint",
    "isdisjoint",
    "is_subset",
    "issubset",
    "is_proper_subset",
    "is_superset",
    "issuperset",
    "is_proper_superset",
]


def observed(call):
    try:
        value = call()
        return type(value).__name__, str(value)
    except _sympy_bela.NativeCallError as error:
        return error.args
    except Exception as error:  # noqa: BLE001 - reference exception contract
        return type(error).__name__, str(error)


@pytest.mark.parametrize("method", METHODS)
def test_nontrivial_defaults_and_composed_results(method):
    a, b = sr.FiniteSet(1, 2), sr.FiniteSet(2, 3)
    expected = observed(lambda: getattr(sp.FiniteSet(1, 2), method)(sp.FiniteSet(2, 3)))

    def call():
        return getattr(a, method)(b)

    assert observed(call) == expected
    result = call()
    if isinstance(result, sr.Set):
        assert observed(lambda: result.contains(2)) == observed(
            lambda: getattr(sp.FiniteSet(1, 2), method)(sp.FiniteSet(2, 3)).contains(2)
        )
        assert result.func(*result.args) == result


@pytest.mark.parametrize(
    "method", ["intersect", "is_disjoint", "is_subset", "is_superset"]
)
def test_aliases_delegate_without_erasing_runtime_result_identity(method):
    marker = []
    seen = []

    class Custom(sr.Set):
        def __new__(cls):
            return sr.Basic.__new__(cls)

    def callback(self, other):
        seen.append((self, other))
        return marker

    setattr(Custom, method, callback)
    obj = Custom()
    other = sr.FiniteSet(1)
    alias = {
        "intersect": "intersection",
        "is_disjoint": "isdisjoint",
        "is_subset": "issubset",
        "is_superset": "issuperset",
    }[method]
    assert getattr(obj, alias)(other) is marker
    assert seen == [(obj, other)]
    if method == "is_subset":
        assert other.is_superset(obj) is marker
        assert seen[-1] == (obj, other)


def test_powerset_runtime_hook_preserves_identity_and_exception():
    marker = []
    failure = RuntimeError("powerset callback marker")

    class Custom(sr.Set):
        def __new__(cls):
            return sr.Basic.__new__(cls)

        def _eval_powerset(self):
            return marker

    obj = Custom()
    assert obj.powerset() is marker

    def broken(self):
        raise failure

    Custom._eval_powerset = broken
    with pytest.raises(RuntimeError) as caught:
        obj.powerset()
    assert caught.value is failure


@pytest.mark.parametrize("answer", [None, True, False, 0, 1, 3, "symbol", "list"])
def test_contains_runtime_protocol_matches_reference(answer):
    def probe(lib):
        seen = []
        result = (
            lib.Symbol("callback_x")
            if answer == "symbol"
            else []
            if answer == "list"
            else answer
        )

        class Custom(lib.Set):
            def __new__(cls):
                return lib.Basic.__new__(cls)

            def _contains(self, other):
                seen.append(other)
                return result

        actual = observed(lambda: Custom().contains(1))
        assert seen == [lib.Integer(1)]
        return actual

    assert probe(sr) == probe(sp)


def test_sympify_error_keeps_none_operand():
    with pytest.raises(sr.SympifyError) as caught:
        sr.Interval(0, 1).complement(None)
    assert caught.value.expr is None
    assert str(caught.value) == "SympifyError: None"
