"""PH2 constructor and metadata invariance over the common operation table."""
import copy
import pickle

import pytest
import sympy
from sympy.physics.quantum import Dagger as SourceDagger
from sympy.physics.quantum import TensorProduct as SourceTensorProduct
from sympy_bela.sympy import Symbol
from sympy_bela.sympy.physics.quantum import Dagger, Ket, TensorProduct


@pytest.mark.parametrize("protocol", range(2, 6))
def test_registered_subclass_reconstruction(protocol):
    state = Ket("ph2_state")
    for clone in (copy.copy(state), copy.deepcopy(state), pickle.loads(pickle.dumps(state, protocol))):
        assert type(clone) is Ket
        assert clone == state
        assert clone.label == state.label
        assert clone.hilbert_space == state.hilbert_space


def test_unsympified_none_keeps_source_contract():
    assert Dagger(None).args == SourceDagger(None).args == (None,)
    errors = []
    for ctor in (TensorProduct, SourceTensorProduct):
        with pytest.raises(AttributeError) as caught:
            ctor(None)
        errors.append(str(caught.value))
    assert errors[0] == errors[1]


def test_sequence_labels_are_identifiers_not_parsed_expressions():
    actual = Ket(("E", "I"))
    from sympy.physics.quantum import Ket as SourceKet

    expected = SourceKet(("E", "I"))
    assert str(actual) == str(expected)
    assert actual.label[0][0] == Symbol("E")
    assert expected.label[0][0] == sympy.Symbol("E")
