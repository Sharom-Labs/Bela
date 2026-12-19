"""Circuit utilities (find/replace_subcircuit, random_insert, random_reduce,
convert_to_real_indices) against SymPy, beyond the gate-tuple inputs of the
guarded upstream sympy/physics/quantum/tests/test_circuitutils.py."""

import importlib

import pytest
from compat_imports import import_compat


def _cu(lib):
    return importlib.import_module(f"{lib}.physics.quantum.circuitutils")


@pytest.mark.parametrize(
    "name,args,kwargs",
    [
        ("find_subcircuit", ((1, 2, 3, 2, 3), (2, 3)), {}),
        ("find_subcircuit", ("aaaaab", "aab"), {}),
        ("find_subcircuit", ((1, 2, 3), (3,)), {"start": -1}),
        ("find_subcircuit", ((1, 2, 3), (4,)), {"end": 9}),
        ("replace_subcircuit", ((1, 2, 3), (2,)), {"replace": (8, 9)}),
        ("replace_subcircuit", ([1, 2, 3], [2]), {"replace": [8]}),
        ("replace_subcircuit", ("abcabc", "bc"), {"replace": "!"}),
        ("replace_subcircuit", ([1, 2, 3], [4]), {}),
    ],
)
def test_subcircuit_sequences(name, args, kwargs):
    outputs = []
    for library in ("sympy", "sympy_bela"):
        fn = getattr(_cu(library), name)
        try:
            value = fn(*args, **kwargs)
            outputs.append((type(value).__name__, str(value)))
        except (TypeError, ValueError, IndexError) as error:
            outputs.append((type(error).__name__, str(error)))
    assert outputs[0] == outputs[1]


def test_replace_subcircuit_keeps_user_items():
    from sympy_bela.sympy.physics.quantum.circuitutils import replace_subcircuit

    circuit = [1]
    assert replace_subcircuit(circuit, [2]) is circuit
    left = int("123456789123456789")
    right = float("1.23456789")
    inserted = int("987654321987654321")
    result = replace_subcircuit((left, 2, right), (2,), replace=(inserted,))
    assert result[0] is left
    assert result[1] is inserted
    assert result[2] is right


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_random_insert_tuple_and_mul_circuits(lib):
    root = import_compat(lib)
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    cu = _cu(lib)
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)
    assert cu.random_insert((x,), [(y,), (z,)], [0, 1]) == (z, x)
    assert cu.random_insert(x * y, [(z,)], [1, 0]) == (x, z, y)
    assert cu.random_insert((x,), [(y,), (z,)], root.Tuple(0, 1)) == (z, x)
    circuit = [x, y]
    assert cu.random_insert(circuit, []) is circuit


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_random_reduce_gate_identities(lib):
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    search = importlib.import_module(f"{lib}.physics.quantum.identitysearch")
    cu = _cu(lib)
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)
    xx, yy = search.GateIdentity(x, x), search.GateIdentity(y, y)
    assert cu.random_reduce((x, x, y), [xx], [0]) == (y,)
    assert cu.random_reduce((x, x, y, y), [xx, yy], [1]) == (x, x)
    circuit = (z, z)
    assert cu.random_reduce(circuit, [xx, yy], [0, 0]) is circuit


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_random_reduce_respects_identity_subclass(lib):
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    search = importlib.import_module(f"{lib}.physics.quantum.identitysearch")
    x, y, z = gates.X(0), gates.Y(0), gates.Z(0)

    class ScalarIdentity(search.GateIdentity):
        @property
        def equivalent_ids(self):
            return {(x, x)}

    identity = ScalarIdentity(x, y, z)
    assert _cu(lib).random_reduce((x, x, y), [identity], [0]) == (y,)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_convert_to_real_indices_nested_controls_and_map(lib):
    module = _cu(lib)
    gates = importlib.import_module(f"{lib}.physics.quantum.gate")
    root = import_compat(lib)
    i, j = root.symbols("i j")
    x = gates.X(i)
    controlled = gates.CGate((i,), gates.X(j))
    mapping = {i: "2", j: 0}
    result = module.convert_to_real_indices((controlled, x), mapping)
    assert result == (gates.CGate((2,), gates.X(0)), gates.X(2))
    assert type(result[0]) is type(controlled)
    assert type(result[1]) is type(x)
    assert mapping == {i: "2", j: 0}
    assert module.convert_to_real_indices(((i, (j,)),), mapping) == (
        (root.Integer(2), (root.Integer(0),)),
    )
