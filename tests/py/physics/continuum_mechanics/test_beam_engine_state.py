"""PH3 preparation: live state contract, not a portable snapshot contract.

Compile/runtime-unverified until builds open. Compare with installed SymPy;
none of the migration's dictionary/identity gaps may be hidden by xfails.
"""

import copy
import importlib
import pickle
import warnings

import pytest
from compat_imports import import_compat


def api(library):
    root = import_compat(library)
    beam = importlib.import_module(f"{library}.physics.continuum_mechanics.beam")
    return root, beam.Beam


def observe(library, action):
    root, Beam = api(library)
    return action(root, Beam)


def parity(action):
    assert observe("sympy_bela", action) == observe("sympy", action)


@pytest.mark.parametrize("deep", [False, True])
def test_copy_shares_or_forks_mutable_state(deep):
    def case(root, Beam):
        beam = Beam(5, 2, 3)
        beam.bc_slope.append((0, 0))
        beam.user_data = [beam.bc_slope, beam.bc_slope]
        duplicate = (copy.deepcopy if deep else copy.copy)(beam)
        duplicate.bc_slope.append((1, 2))
        duplicate.length = 17
        return (
            duplicate is not beam,
            duplicate.bc_slope is beam.bc_slope,
            duplicate.user_data[0] is duplicate.user_data[1],
            duplicate.user_data[0] is duplicate.bc_slope,
            repr(beam.bc_slope),
            repr(duplicate.bc_slope),
            str(beam.length),
            str(duplicate.length),
        )

    parity(case)


@pytest.mark.parametrize("protocol", range(6))
def test_pickle_preserves_mutable_graph(protocol):
    def case(root, Beam):
        beam = Beam(5, 2, 3)
        beam.bc_slope.append((0, 0))
        beam.user_data = [beam.bc_slope, beam.bc_slope]
        with warnings.catch_warnings(record=True) as emitted:
            warnings.simplefilter("always")
            try:
                restored = pickle.loads(pickle.dumps(beam, protocol=protocol))
            except Exception as error:
                # SymPy Basic rejects protocols 0/1. Match that frontier too,
                # rather than requiring unsupported round trips to succeed.
                return (
                    "error",
                    type(error).__name__,
                    str(error),
                    [(type(w.message).__name__, str(w.message)) for w in emitted],
                )
        restored.bc_slope.append((2, 3))
        return (
            type(restored) is Beam,
            str(restored),
            restored.user_data[0] is restored.user_data[1],
            restored.user_data[0] is restored.bc_slope,
            restored.bc_slope is beam.bc_slope,
            repr(restored.bc_slope),
            repr(beam.bc_slope),
            [(type(w.message).__name__, str(w.message)) for w in emitted],
        )

    parity(case)


def test_failed_geometry_setter_clears_cross_section_first():
    def case(root, Beam):
        shape = root.Polygon((0, 0), (2, 0), (2, 2), (0, 2))
        beam = Beam(5, 2, shape)
        moment = beam.second_moment
        try:
            beam.second_moment = shape
        except Exception as error:
            failure = type(error).__name__, str(error)
        else:
            failure = None
        return failure, beam.cross_section is None, beam.second_moment == moment

    parity(case)


@pytest.mark.parametrize("via", ["fixed", "hinge", "unknown"])
@pytest.mark.parametrize("moment", [5, 7])
def test_join_keeps_constructor_quirks_and_piecewise_policy(via, moment):
    def case(root, Beam):
        first, second = Beam(2, 3, 5), Beam(3, 3, moment)
        joined = first.join(second, via)
        if joined is None:
            return None
        return (
            str(joined),
            str(joined.length),
            str(joined.second_moment),
            str(joined.area),
            str(joined.variable),
            str(joined.load),
        )

    parity(case)


def test_join_rejects_different_material():
    def case(root, Beam):
        try:
            Beam(2, 3, 5).join(Beam(3, 4, 5))
        except Exception as error:
            return type(error).__name__, str(error)
        return None

    parity(case)
