"""Live-source state-machine checks, including cyclic ownership and hooks."""

import copy
import inspect
import pickle

import pytest
import sympy.combinatorics.rewritingsystem_fsm as reference
import sympy_bela.sympy.combinatorics.rewritingsystem_fsm as native


@pytest.mark.parametrize("lib", [reference, native])
def test_aliases_replacement_and_live_writes(lib):
    alphabet = ["a", "b"]
    machine = lib.StateMachine("machine", alphabet)
    assert machine.automaton_alphabet is alphabet
    states = machine.states
    start = states["start"]
    assert start.state_machine is machine
    assert start.state_type == "s"
    machine.add_state("end", "dead", [1])
    end = states["end"]
    assert end.state_machine is machine
    assert end.state_type == "d"
    transitions = start.transitions
    start.add_transition("a", end)
    assert transitions["a"] is end
    start.__dict__ = {"transitions": {}, "extra": alphabet}
    start.add_transition("b", machine)
    assert start.transitions == {"b": machine}
    assert transitions == {"a": end}
    machine.states = {}
    machine.add_state("new", "accept")
    assert list(machine.states) == ["new"]
    assert list(states) == ["start", "end"]
    assert repr(machine) == "machine"


@pytest.mark.parametrize("lib", [reference, native])
def test_copy_and_pickle_cycles(lib):
    machine = lib.StateMachine("M", ["a"])
    machine.add_state("q", "d")
    machine.states["start"].add_transition("a", machine.states["q"])
    shallow = copy.copy(machine)
    assert shallow.states is machine.states
    assert shallow.states["start"].state_machine is machine
    for deep in [
        copy.deepcopy(machine),
        *(pickle.loads(pickle.dumps(machine, p)) for p in range(6)),
    ]:
        assert deep.states is not machine.states
        assert deep.states["start"].state_machine is deep
        assert deep.states["q"].state_machine is deep
        assert deep.states["start"].transitions["a"] is deep.states["q"]
        assert repr(deep) == "M"


def test_all_signatures():
    for cls, methods in (
        ("State", ("__init__", "add_transition")),
        ("StateMachine", ("__init__", "__repr__", "add_state")),
    ):
        for name in methods:
            assert inspect.signature(
                getattr(getattr(native, cls), name)
            ) == inspect.signature(getattr(getattr(reference, cls), name))
