"""Tensor pattern matching (``Tensor.matches``/``_matches``,
``WildTensorIndex.matches``, ``WildTensorHead``) against SymPy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def owner(root):
    return importlib.import_module(root + ".tensor.tensor")


@pytest.mark.parametrize(
    "path", ["Tensor.matches", "Tensor._matches", "WildTensorIndex.matches"]
)
def test_signature(path):
    def resolve(root):
        cls, name = path.split(".")
        return getattr(getattr(owner(root), cls), name)

    assert inspect.signature(resolve("sympy_bela")) == inspect.signature(resolve("sympy"))


@pytest.mark.parametrize("name", ["matches", "_matches"])
@pytest.mark.parametrize(
    "case", ["equal", "head", "index", "wild", "reversed", "scalar"]
)
def test_tensor_matches(name, case):
    def run(root):
        module = owner(root)
        lib = import_compat(root)
        space = module.TensorIndexType("L", dim=3)
        i, j = module.tensor_indices("i j", space)
        w = module.WildTensorIndex("w", space)
        a = module.TensorHead(
            "A", [space, space], module.TensorSymmetry.fully_symmetric(2)
        )
        b = module.TensorHead("B", [space, space])
        query = a(w, j) if case in ("wild", "reversed") else a(i, j)
        target = {
            "equal": a(i, j),
            "head": b(i, j),
            "index": a(j, i),
            "wild": a(i, j),
            "reversed": a(j, i),
            "scalar": lib.Symbol("x"),
        }[case]
        previous = {lib.Symbol("x"): 7}
        result = getattr(query, name)(target, previous)
        assert previous == {lib.Symbol("x"): 7}
        return (
            None
            if result is None
            else sorted((str(k), str(v), type(v).__name__) for k, v in result.items())
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", ["matches", "_matches"])
@pytest.mark.parametrize("conflict", [False, True])
def test_negative_wildcard_prior_mapping(name, conflict):
    def run(root):
        module = owner(root)
        space = module.TensorIndexType("L", dim=3)
        i, j = module.tensor_indices("i j", space)
        w = module.WildTensorIndex("w", space)
        head = module.TensorHead("A", [space, space])
        previous = {-w: -j if conflict else -i}
        result = getattr(head(w, j), name)(head(i, j), previous)
        return (
            None
            if result is None
            else sorted((str(k), str(v)) for k, v in result.items())
        )

    assert run("sympy_bela") == run("sympy")


def test_wild_tensor_keeps_its_distinct_matching_behavior():
    def run(root):
        module = owner(root)
        space = module.TensorIndexType("L", dim=3)
        i = module.TensorIndex("i", space)
        wild = module.WildTensorHead("W", [space])(i)
        target = module.TensorHead("A", [space])(i)
        result = wild.matches(target)
        return (
            None
            if result is None
            else sorted((str(k), str(v)) for k, v in result.items())
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("ignore", [False, True])
@pytest.mark.parametrize("up", [False, True])
@pytest.mark.parametrize("target_up", [False, True])
@pytest.mark.parametrize("same_type", [False, True])
def test_wild_index_matches(ignore, up, target_up, same_type):
    def run(root):
        lib = import_compat(root)
        module = owner(root)
        space = module.TensorIndexType("L", dim=3)
        target_space = space if same_type else module.TensorIndexType("M", dim=3)
        wild = module.WildTensorIndex("w", space, up, ignore)
        index = module.TensorIndex("i", target_space, target_up)
        prior = {lib.Symbol("x"): lib.Integer(7)}
        before = dict(prior)
        result = wild.matches(index, prior, old=True)
        assert prior == before
        assert result is not prior
        return (
            None
            if result is None
            else sorted((str(k), str(v)) for k, v in result.items())
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("explicit", [False, True])
def test_wild_index_default_result_is_fresh(explicit):
    for root in ("sympy_bela", "sympy"):
        module = owner(root)
        space = module.TensorIndexType("L", dim=3)
        wild, index = module.WildTensorIndex("w", space), module.TensorIndex("i", space)
        args = [index, None] if explicit else [index]
        first, second = wild.matches(*args), wild.matches(*args)
        assert first == second == {wild: index}
        assert first is not second
