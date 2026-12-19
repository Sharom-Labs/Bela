"""Commutator evaluation hooks and canonical ordering, against SymPy.

Upstream sympy/physics/quantum/tests/test_commutator.py (guarded) covers the
plain operator, Pauli and boson results; these add the hook fallbacks, the
remaining eval branches and subclass construction."""

import importlib

import pytest
from compat_imports import import_compat


def _classes(lib):
    operator = importlib.import_module(f"{lib}.physics.quantum.operator").Operator
    comm = importlib.import_module(f"{lib}.physics.quantum.commutator").Commutator
    return operator, comm


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_reverse_result_is_negated_and_hints_preserved(lib):
    root = import_compat(lib)
    operator, comm = _classes(lib)
    x = root.Symbol("x")
    result = root.Symbol("z") + root.Integral(x, x)

    class ALeft(operator):
        def _eval_commutator(self, other, **hints):
            assert hints == {"deep": False, "sentinel": 5}
            raise NotImplementedError("try reverse")

    class BRight(operator):
        def _eval_commutator(self, other, **hints):
            assert hints == {"deep": False, "sentinel": 5}
            return result

    a, b = ALeft("A"), BRight("B")
    owner = comm(a, b)
    assert owner.args == (a, b)
    assert owner.doit(deep=False, sentinel=5) == -result


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_none_first_hook_does_not_reverse(lib):
    operator, comm = _classes(lib)

    class ALeft(operator):
        def _eval_commutator(self, other, **hints):
            return None

    class BRight(operator):
        def _eval_commutator(self, other, **hints):
            raise AssertionError("do not reverse after None")

    a, b = ALeft("A"), BRight("B")
    assert comm(a, b).doit() == a * b - b * a


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_reverse_none_is_multiplied_not_treated_as_missing(lib):
    operator, comm = _classes(lib)

    class ALeft(operator):
        def _eval_commutator(self, other, **hints):
            raise NotImplementedError

    class BRight(operator):
        def _eval_commutator(self, other, **hints):
            return None

    with pytest.raises(TypeError, match="unsupported operand"):
        comm(ALeft("A"), BRight("B")).doit()


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_eval_canonicalization(lib):
    root = import_compat(lib)
    operator, comm = _classes(lib)
    a, b = operator("A"), operator("B")
    assert comm.eval(root.Symbol("x"), a) == 0
    assert comm.eval(a, b) is None


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_subclass_constructor_and_reordering_sign(lib):
    operator, comm = _classes(lib)
    events = []

    class Bracket(comm):
        def __new__(cls, a, b):
            events.append((a, b))
            return super().__new__(cls, a, b)

    a, b = operator("A"), operator("B")
    expected = -Bracket(a, b)
    events.clear()
    assert Bracket.eval(b, a) == expected
    assert events == [(a, b)]
