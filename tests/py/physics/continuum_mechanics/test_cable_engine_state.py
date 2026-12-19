"""Cable's A7 owner preserves the source's ordinary dictionary/container graph."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


def parity(action):
    def observe(library):
        root = import_compat(library)
        Cable = importlib.import_module(
            f"{library}.physics.continuum_mechanics.cable"
        ).Cable
        return action(root, Cable)

    assert observe("sympy_bela") == observe("sympy")


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_preserves_nested_aliases(protocol):
    def case(root, Cable):
        cable = Cable(("A", 0, 0), ("B", 5, 2))
        cable.user = [cable.loads, cable.loads["point_load"]]
        try:
            restored = pickle.loads(pickle.dumps(cable, protocol))
        except Exception as error:
            return type(error).__name__, str(error)
        return (
            type(restored) is Cable,
            restored.loads is not cable.loads,
            restored.user[0] is restored.loads,
            restored.user[1] is restored.loads["point_load"],
            repr(restored.supports),
            repr(restored.reaction_loads),
        )

    parity(case)
