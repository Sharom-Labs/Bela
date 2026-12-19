"""The complete Qasm container graph has one owner and source copy semantics."""

import copy
import pickle

import pytest
from sympy.physics.quantum.qasm import Qasm as SourceQasm
from sympy_bela.sympy.physics.quantum.qasm import Qasm


def make(cls):
    return cls("qubit q0", "qubit q1", "x q0", ph2_extra=17)


def observe(obj):
    return (list(obj.labels), dict(obj.inits), str(obj.get_circuit()), dict(obj.kwargs))


def test_retained_aliases_and_shallow_copy_match_source():
    actual, expected = make(Qasm), make(SourceQasm)
    a, e = copy.copy(actual), copy.copy(expected)
    labels, source_labels = actual.labels, expected.labels
    actual.qubit("q2")
    expected.qubit("q2")
    assert a.labels is labels
    assert e.labels is source_labels
    assert observe(actual) == observe(expected)
    assert observe(a) == observe(e)
    actual.__dict__["ph2_user"] = labels
    expected.__dict__["ph2_user"] = source_labels
    assert actual.ph2_user is actual.labels


@pytest.mark.parametrize("protocol", range(6))
def test_deepcopy_and_pickle_graph(protocol):
    actual, expected = make(Qasm), make(SourceQasm)
    actual.ph2_alias, expected.ph2_alias = actual.labels, expected.labels
    pairs = [(copy.deepcopy(actual), copy.deepcopy(expected))]
    if protocol < 2:
        errors = []
        for owner in (actual, expected):
            with pytest.raises(NotImplementedError) as caught:
                pickle.dumps(owner, protocol)
            errors.append(str(caught.value))
        assert errors[0] == errors[1]
    else:
        pairs.append(
            (
                pickle.loads(pickle.dumps(actual, protocol)),
                pickle.loads(pickle.dumps(expected, protocol)),
            )
        )
    for a, e in pairs:
        assert observe(a) == observe(e)
        assert a.labels is not actual.labels
        assert a.labels is a.ph2_alias
        assert e.labels is e.ph2_alias
