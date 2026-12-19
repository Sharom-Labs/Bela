"""Qasm program objects and helpers against SymPy, beyond the guarded upstream
sympy/physics/quantum/tests/test_qasm.py (label queries, qubit registration,
no-op and defbox commands, duck-typed flip_index)."""

import importlib
import inspect

import pytest


def _qasm(lib):
    return importlib.import_module(f"{lib}.physics.quantum.qasm")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_get_circuit_keeps_program_and_empty_is_one(lib):
    module = _qasm(lib)
    q = module.Qasm("qubit q0", "qubit q1", "h q0", "cnot q0,q1")
    before = list(q.circuit)
    q.get_circuit()
    assert q.circuit == before
    empty = module.Qasm().get_circuit()
    assert type(empty) is int and empty == 1


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_defbox_prints_diagnostic_and_ignores_receiver(lib, capsys):
    cls = _qasm(lib).Qasm

    class Poison:
        def __getattribute__(self, name):
            raise AssertionError("receiver must not be inspected")

    assert cls.defbox(Poison(), "box", 3) is None
    assert (
        capsys.readouterr().out == "defbox not supported yet. Skipping:  ('box', 3)\n"
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_flip_index_reflected_and_first_failure(lib):
    flip = _qasm(lib).flip_index

    class Index:
        def __rsub__(self, value):
            assert value == 7
            return 3.5

    assert flip(Index(), 7) == 2.5

    class Width:
        def __sub__(self, value):
            raise LookupError("first subtraction failed")

    with pytest.raises(LookupError, match="first subtraction failed"):
        flip(object(), Width())


def test_index_signature():
    from sympy.physics.quantum.qasm import Qasm as Reference
    from sympy_bela.sympy.physics.quantum.qasm import Qasm

    assert str(inspect.signature(Qasm.index)) == str(inspect.signature(Reference.index))


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_index(lib):
    obj = _qasm(lib).Qasm("qubit q0", "qubit q1", "qubit q2")
    assert obj.index("q0") == 2
    assert obj.index("q2") == 0
    assert obj.labels == ["q0", "q1", "q2"]
    with pytest.raises(ValueError):
        obj.index("missing")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_indices_returns_fresh_list(lib):
    obj = _qasm(lib).Qasm("qubit q0", "qubit q1", "qubit q2")
    targets = ["q0", "q2", "q0"]
    result = obj.indices(iter(targets))
    assert type(result) is list
    assert result == [2, 0, 2]
    result.append(4)
    assert obj.labels == ["q0", "q1", "q2"]
    assert targets == ["q0", "q2", "q0"]
    assert obj.indices([]) == []


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_get_labels_reversed_in_fresh_list(lib):
    obj = _qasm(lib).Qasm("qubit q0", "qubit q1", "qubit q2")
    result = obj.get_labels()
    assert type(result) is list
    assert result == ["q2", "q1", "q0"]
    assert obj.labels == ["q0", "q1", "q2"]
    result.append("new")
    assert obj.labels == ["q0", "q1", "q2"]


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_nop_has_no_side_effects(lib):
    cls = _qasm(lib).Qasm
    obj = cls("qubit q0", "nop")
    fields = {
        name: getattr(obj, name) for name in ("labels", "circuit", "defs", "inits")
    }
    before = {name: repr(value) for name, value in fields.items()}

    class Untouched:
        def __getattribute__(self, name):
            raise AssertionError(name)

    assert obj.nop(Untouched(), None, "ignored") is None
    assert cls.nop(Untouched(), Untouched()) is None
    assert cls.nop(None) is None
    for name, value in fields.items():
        assert getattr(obj, name) is value
        assert repr(value) == before[name]
    with pytest.raises(TypeError):
        obj.nop(unexpected=True)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_qubit_registration(lib):
    obj = _qasm(lib).Qasm()
    labels, inits = obj.labels, obj.inits
    assert obj.qubit("q0", "+") is None
    assert obj.qubit("q1", 0) is None
    assert labels is obj.labels and inits is obj.inits
    assert labels == ["q0", "q1"]
    assert inits == {"q0": "+"}
    with pytest.raises(TypeError, match="unhashable"):
        obj.qubit([], True)
    assert obj.labels == ["q0", "q1", []]
    assert obj.inits == {"q0": "+"}


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_get_indices_missing_label(lib):
    with pytest.raises(ValueError):
        _qasm(lib).get_indices(iter(["q0", "missing", "q0"]), ["q0"])
