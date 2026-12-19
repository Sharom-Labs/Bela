"""Index queries on tensor expressions (``get_indices``, ``get_free_indices``,
``get_dummy_indices``, ``substitute_indices``) against SymPy."""

import importlib
import inspect

import pytest

NAMES = ("get_indices", "get_free_indices", "get_dummy_indices")


def module(root):
    return importlib.import_module(root + ".tensor.tensor")


def resolve(root, path):
    value = module(root)
    for part in path.split("."):
        value = getattr(value, part)
    return value


@pytest.mark.parametrize(
    "path",
    [
        *NAMES,
        "substitute_indices",
        "TensAdd.get_free_indices",
        "TensorElement.get_indices",
    ],
)
def test_signature(path):
    assert inspect.signature(resolve("sympy_bela", path)) == inspect.signature(
        resolve("sympy", path)
    )


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("value", [None, False, 0, 1.5, "x", [], {}, (), object()])
def test_non_tensor_is_empty_tuple_without_sympification(name, value):
    for root in ("sympy", "sympy_bela"):
        assert getattr(module(root), name)(value) == ()


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize("kind", ["atom", "free_product", "contracted", "sum"])
def test_real_tensor_graphs(name, kind):
    def run(root):
        owner = module(root)
        L = owner.TensorIndexType("L", dim=3)
        i, j = owner.tensor_indices("i j", L)
        A, B = [owner.TensorHead(n, [L]) for n in ("A", "B")]
        value = {
            "atom": A(i),
            "free_product": A(i) * B(j),
            "contracted": A(i) * B(-i),
            "sum": A(i) + B(i),
        }[kind]
        result = getattr(owner, name)(value)
        return type(result).__name__, [str(index) for index in result]

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("pairs", [False, True])
def test_tensadd_free_indices(pairs):
    def run(root):
        owner = module(root)
        L = owner.TensorIndexType("L", dim=3)
        i, j = owner.tensor_indices("i j", L)
        A, B, C = [owner.TensorHead(n, [L]) for n in ("A", "B", "C")]
        value = A(i) * B(-i) + C(j) * B(-j) if pairs else A(i) + B(i)
        result = value.get_free_indices()
        return type(result).__name__, list(map(str, result))

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("fixed", [0, 1, 2])
def test_tensor_element_indices(fixed):
    def run(root):
        owner = module(root)
        space = owner.TensorIndexType("L", dim=3)
        i, j = owner.tensor_indices("i j", space)
        head = owner.TensorHead("A", [space, space])
        element = owner.TensorElement(head(i, j), {i: fixed})
        return str(element.get_indices())

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", [None, False, 0, 1.5, "x", [], {}, (), object()])
def test_substitute_indices_returns_non_tensor_unchanged(value):
    for root in ("sympy", "sympy_bela"):
        assert module(root).substitute_indices(value, object(), (1,)) is value


@pytest.mark.parametrize("kind", ["atom", "product", "contraction", "sum"])
@pytest.mark.parametrize("variance", [False, True])
def test_real_tensor_substitution(kind, variance):
    def run(root):
        owner = module(root)
        L = owner.TensorIndexType("L", dim=3)
        i, j, k = owner.tensor_indices("i j k", L)
        A, B = [owner.TensorHead(name, [L]) for name in ("A", "B")]
        values = {
            "atom": A(i),
            "product": A(i) * B(j),
            "contraction": A(i) * B(-i),
            "sum": A(i) + B(i),
        }
        return str(owner.substitute_indices(values[kind], (i, -k if variance else k)))

    assert run("sympy_bela") == run("sympy")
