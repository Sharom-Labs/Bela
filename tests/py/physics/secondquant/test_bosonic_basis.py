"""Bosonic bases (VarBosonicBasis, FixedBosonicBasis) and matrix_rep, against
live SymPy."""

import copy
import importlib
import inspect
import pickle

import pytest
import sympy.physics.secondquant as reference
import sympy_bela.sympy.physics.secondquant as ours
from compat_imports import import_compat


def observe(module, action):
    try:
        return ("ok", action(module))
    except Exception as error:  # noqa: BLE001 - compare the oracle's exception
        return (type(error).__name__, str(error))


def same(action):
    assert observe(ours, action) == observe(reference, action)


@pytest.mark.parametrize("cls", ["VarBosonicBasis", "FixedBosonicBasis"])
def test_signatures(cls):
    for name in ("__init__", "__getitem__", "__len__", "__repr__", "index", "state"):
        a, b = getattr(getattr(ours, cls), name), getattr(getattr(reference, cls), name)
        assert str(inspect.signature(a)) == str(inspect.signature(b))


@pytest.mark.parametrize("size", [-3, 0, 1, 4, True, 1.5, "3", None])
def test_states_and_errors(size):
    same(lambda m: (repr(m.VarBosonicBasis(size)), len(m.VarBosonicBasis(size))))


def test_access_and_mutation():
    def action(m):
        b = m.VarBosonicBasis(4)
        alias = b.basis
        result = [repr(b), str(b[2]), b.index(b.state(3)), repr(b[::-1])]
        b.basis.append("extra")
        return result + [len(b), b[-1], b.n_basis, alias is b.basis]

    same(action)


@pytest.mark.parametrize("index", [8, -9, "x", 1.2])
def test_index_errors(index):
    same(lambda m: m.VarBosonicBasis(3)[index])


def test_exact_input_and_overrides():
    def action(m):
        calls = []

        class Size:
            def __index__(self):
                calls.append("index")
                return 2

        size = Size()
        b = m.VarBosonicBasis(size)

        class Sub(m.VarBosonicBasis):
            def state(self, i):
                return ("state", i)

        s = Sub(3)
        b.state = lambda i: ("instance", i)
        return [b.n_max is size, calls, b[7], s[4]]

    same(action)


@pytest.mark.parametrize(
    "cls,args", [("VarBosonicBasis", (3,)), ("FixedBosonicBasis", (2, 3))]
)
@pytest.mark.parametrize(
    "mode", ["copy", "deepcopy", *range(pickle.HIGHEST_PROTOCOL + 1)]
)
def test_copy_and_pickle(cls, args, mode):
    def action(m):
        b = getattr(m, cls)(*args)
        b.alias = b.basis
        b.loop = b
        if isinstance(mode, int):
            result = pickle.loads(pickle.dumps(b, mode))
        else:
            result = getattr(copy, mode)(b)
        return [
            type(result) is getattr(m, cls),
            result is b,
            result.basis is b.basis,
            result.alias is result.basis,
            result.loop is result,
            repr(result),
            result.n_basis,
            getattr(result, "particle_locations", None),
        ]

    same(action)


# (2, 2) is asserted by the guarded upstream
# sympy/physics/tests/test_secondquant.py::test_fixed_bosonic_basis.
FIXED_INPUTS = [
    (particles, levels)
    for particles in [-2, 0, 1, 2, 3, True, 1.5, "2", None]
    for levels in [-1, 0, 1, 2, 3, 1.5, "2", None]
    if (particles, levels) != (2, 2)
]


@pytest.mark.parametrize("particles,levels", FIXED_INPUTS)
def test_fixed_states_and_errors(particles, levels):
    def action(m):
        b = m.FixedBosonicBasis(particles, levels)
        return [
            repr(b),
            len(b),
            b.particle_locations,
            b.n_basis,
            isinstance(b, m.BosonicBasis),
            [str(x) for x in b.basis],
        ]

    same(action)


@pytest.mark.parametrize(
    ("args", "kwargs"), [((1,), {}), ((), {"unused": 1}), ((1,), {"unused": 2})]
)
def test_base_constructor_rejects_arguments(args, kwargs):
    expected = observe(reference, lambda module: module.BosonicBasis(*args, **kwargs))
    assert expected == ("TypeError", "BosonicBasis() takes no arguments")
    assert (
        observe(ours, lambda module: module.BosonicBasis(*args, **kwargs)) == expected
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_rep_identity_and_empty_basis(lib):
    root = import_compat(lib)
    sq = importlib.import_module(f"{lib}.physics.secondquant")
    basis = sq.VarBosonicBasis(3)
    assert sq.matrix_rep(1, basis) == root.eye(3)
    annihilator = sq.matrix_rep(sq.B(0), basis)
    annihilator[0, 0] = 7
    assert annihilator[0, 0] == 7
    assert sq.matrix_rep(sq.B(0), sq.VarBosonicBasis(0)).shape == (0, 0)


@pytest.mark.parametrize("levels", [(), (2,), (2, 3)])
def test_fixed_basis_sequence_levels_errors(levels):
    same(lambda m: repr(m.FixedBosonicBasis(2, levels)))
