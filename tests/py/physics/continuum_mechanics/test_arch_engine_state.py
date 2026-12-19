"""Arch shares one live A7 graph, including its nested aliases and sets."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


def parity(action):
    def observe(library):
        root = import_compat(library)
        Arch = importlib.import_module(
            f"{library}.physics.continuum_mechanics.arch"
        ).Arch
        return action(root, Arch)

    assert observe("sympy_bela") == observe("sympy")


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_one_memo_across_user_and_domain_fields(protocol):
    def case(root, Arch):
        arch = Arch((0, 0), (10, 0), crown_x=5, crown_y=5)
        arch.user = [arch.get_loads]
        try:
            restored = pickle.loads(pickle.dumps(arch, protocol))
        except NotImplementedError as error:
            if protocol >= 2:
                raise
            return type(error).__name__, str(error)
        return (
            type(restored) is Arch,
            restored.get_loads is not arch.get_loads,
            restored.user[0] is restored.get_loads,
            str(restored.get_shape_eqn),
            repr(restored.supports),
        )

    parity(case)
