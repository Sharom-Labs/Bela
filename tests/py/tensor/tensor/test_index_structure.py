"""The SymPy-private `_IndexStructure` of tensor expressions against SymPy."""

import copy
import importlib
import pickle
from types import SimpleNamespace

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def tensor(request):
    return importlib.import_module(f"{request.param}.tensor.tensor")


def fields(obj):
    return (
        str(obj),
        [str(i) for i in obj.get_indices()],
        [str(i) for i in obj.get_free_indices()],
        obj.dum,
    )


def test_contraction_and_canonicalization(tensor):
    cls = tensor._IndexStructure
    L = tensor.TensorIndexType("Lorentz", dummy_name="L")
    m0, m1, _m2, m3 = tensor.tensor_indices("m0,m1,m2,m3", L)
    obj = cls.from_indices(m0, m1, -m1, m3)
    assert fields(obj) == (
        "_IndexStructure([(m0, 0), (m3, 3)], [(1, 2)], [Lorentz, Lorentz, Lorentz, Lorentz])",
        ["m0", "L_0", "-L_0", "m3"],
        ["m0", "m3"],
        [(1, 2)],
    )
    assert obj._ext_rank == 4
    g, dummies, msym = obj.indices_canon_args()
    assert [g(i) for i in range(6)] == [0, 2, 3, 1, 4, 5]
    assert dummies == [[2, 3]] and msym == [0]
    assert list(map(str, obj._get_lexicographically_sorted_indices())) == [
        "m0",
        "m3",
        "L_0",
        "-L_0",
    ]
    assert obj._get_lexicographically_sorted_index_types() == [L] * 4
    assert fields(obj.perm2tensor([g(i) for i in range(6)])) == fields(obj)
    with pytest.raises(TypeError, match="not subscriptable"):
        obj.perm2tensor(g)
    assert fields(
        cls.from_components_free_dum(
            [SimpleNamespace(index_types=[L] * 4)], obj.free, obj.dum
        )
    ) == fields(obj)
    for protocol in range(2):
        with pytest.raises(
            NotImplementedError,
            match="Only pickle protocol 2 or higher is supported by SymPy",
        ):
            pickle.dumps(obj, protocol)
    for protocol in range(2, 6):
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert fields(restored) == fields(obj)
    assert fields(copy.copy(obj)) == fields(obj)
    assert fields(copy.deepcopy(obj)) == fields(obj)


def test_errors(tensor):
    L = tensor.TensorIndexType("Lorentz", dummy_name="L")
    i = tensor.TensorIndex("i", L)
    for index, direction in [(i, "contravariant"), (-i, "covariant")]:
        with pytest.raises(
            ValueError, match=f"two equal {direction} indices in slots 0 and 1"
        ):
            tensor._IndexStructure.from_indices(index, index)
    with pytest.raises(IndexError, match="list index out of range"):
        tensor._IndexStructure._get_generator_for_dummy_indices(
            [(tensor.TensorIndex("L", L), 0)]
        )
    with pytest.raises(ValueError, match="invalid literal"):
        tensor._IndexStructure._get_generator_for_dummy_indices(
            [(tensor.TensorIndex("L_x", L), 0)]
        )
    with pytest.raises(AssertionError):
        tensor._IndexStructure._replace_dummy_names([i], [], [])
    with pytest.raises(AttributeError, match="sort"):
        tensor._IndexStructure([], (), [], [])


def test_empty(tensor):
    obj = tensor._IndexStructure.from_indices()
    assert fields(obj) == ("_IndexStructure([], [], [])", [], [], [])
    g, d, msym = obj.indices_canon_args()
    assert [g(0), g(1)] == [0, 1] and d == [] and msym == []
