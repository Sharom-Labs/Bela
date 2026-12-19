"""Native generator kind (contract A3.4, G7), side by side with SymPy.

Proof family: ``_IndPos`` (``__iter__`` is ``yield from [self.arg,
self.rel]``). Based on lane B's prototype tests.
"""

import copy
import pickle
import types

import pytest
import sympy.tensor.array.expressions.array_expressions as reference
import sympy_bela.sympy.tensor.array.expressions.array_expressions as ours

MODULES = (reference, ours)


def run(module):
    owner = module._IndPos(1, 2)
    it = iter(owner)
    assert isinstance(it, types.GeneratorType)
    owner.arg, owner.rel = 3, 4
    first = next(it)
    owner.rel = 5
    second = next(it)
    with pytest.raises(StopIteration):
        next(it)
    return first, second


def test_lazy_list_is_built_at_first_next():
    assert run(ours) == run(reference) == (3, 4)


@pytest.mark.parametrize("started", [False, True])
def test_generator_copy_and_pickle_are_refused(started):
    for module in MODULES:
        it = iter(module._IndPos(1, 2))
        if started:
            next(it)
        for f in (copy.copy, copy.deepcopy):
            with pytest.raises(TypeError, match="cannot pickle 'generator' object"):
                f(it)
        for protocol in range(6):
            with pytest.raises(TypeError, match="cannot pickle 'generator' object"):
                pickle.dumps(it, protocol)


@pytest.mark.parametrize("protocol", range(6))
def test_owner_aliases_copy_and_pickle(protocol):
    for module in MODULES:
        value = []
        owner = module._IndPos(value, value)
        assert owner.arg is value is owner.rel
        shallow, deep = copy.copy(owner), copy.deepcopy(owner)
        assert shallow.arg is value is shallow.rel
        assert deep.arg is deep.rel and deep.arg is not value
        restored = pickle.loads(pickle.dumps(owner, protocol))
        assert restored.arg is restored.rel
        assert vars(restored) == vars(owner)
        replacement = {"arg": 3, "rel": 4}
        owner.__dict__ = replacement
        assert owner.__dict__ is replacement
        assert tuple(owner) == (3, 4)


@pytest.mark.parametrize("arg, rel", [(1, 2), (1.8, -2.4), (True, False), ("1", 2)])
def test_percent_integer_format_and_errors(arg, rel):
    def outcome(module):
        owner = module._IndPos(arg, rel)
        try:
            return str(owner), repr(owner)
        except Exception as error:  # noqa: BLE001 - the exception is the observation
            return type(error).__name__, str(error)

    assert outcome(ours) == outcome(reference)
