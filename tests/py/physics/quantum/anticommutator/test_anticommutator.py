"""AntiCommutator evaluation hooks and canonical ordering, against SymPy.

Upstream sympy/physics/quantum/tests/test_anticommutator.py (guarded) covers
the plain operator, Pauli and fermion results; these add the hook fallbacks,
the remaining eval branches and subclass construction."""

import importlib

import pytest
from compat_imports import import_compat


def _classes(lib):
    operator = importlib.import_module(f"{lib}.physics.quantum.operator").Operator
    anti = importlib.import_module(
        f"{lib}.physics.quantum.anticommutator"
    ).AntiCommutator
    return operator, anti


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_reverse_hook_hints_and_result_evaluation(lib):
    root = import_compat(lib)
    operator, anti = _classes(lib)
    x = root.Symbol("x")
    result = root.Add(root.Integral(x, x), root.Symbol("z"), evaluate=False)

    class ALeft(operator):
        def _eval_anticommutator(self, other, **hints):
            assert hints == {"deep": False, "sentinel": 5}
            raise NotImplementedError("try reversed")

    class BRight(operator):
        def _eval_anticommutator(self, other, **hints):
            assert hints == {"deep": False, "sentinel": 5}
            return result

    a, b = ALeft("A"), BRight("B")
    owner = anti(a, b)
    assert owner.args == (a, b)
    assert owner.doit(deep=False, sentinel=5) == root.Symbol("z") + root.Integral(x, x)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_none_hook_does_not_try_reverse(lib):
    operator, anti = _classes(lib)
    events = []

    class ALeft(operator):
        def _eval_anticommutator(self, other, **hints):
            events.append("left")

    class BRight(operator):
        def _eval_anticommutator(self, other, **hints):
            raise AssertionError("None is not NotImplementedError")

    a, b = ALeft("A"), BRight("B")
    assert anti(a, b).doit() == a * b + b * a
    assert events == ["left"]


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_unrelated_hook_errors_propagate(lib):
    operator, anti = _classes(lib)

    class ALeft(operator):
        def _eval_anticommutator(self, other, **hints):
            raise ValueError("do not catch me")

    a, b = ALeft("A"), operator("B")
    with pytest.raises(ValueError, match="do not catch me"):
        anti(a, b).doit()


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_eval_canonicalization(lib):
    root = import_compat(lib)
    operator, anti = _classes(lib)
    a, b = operator("A"), operator("B")
    assert anti.eval(root.S.Zero, a) == 0
    assert anti.eval(a, b) is None
    assert anti.eval(-2 * a, 3 * b) == -6 * anti(a, b)
    assert anti.eval(root.Symbol("x"), a) == 2 * root.Symbol("x") * a


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_subclass_constructor_is_used_when_reordering(lib):
    operator, anti = _classes(lib)
    events = []

    class Bracket(anti):
        def __new__(cls, a, b):
            events.append((a, b))
            return super().__new__(cls, a, b)

    a, b = operator("A"), operator("B")
    result = Bracket.eval(b, a)
    assert type(result) is Bracket
    assert result.args == (a, b)
    assert events == [(a, b)]
