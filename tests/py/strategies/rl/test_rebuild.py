"""Reconstruction respects opaque objects, live globals, and source call order."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


@pytest.mark.parametrize("shape", [(), (1,), (1, 2), ((1,), 2), ((1, 2), (3, (4,)))])
def test_recursive_duck_trees(shape):
    def run(root):
        events = []

        class Leaf:
            is_Atom = True

            def __init__(self, value):
                self.value = value

        class Node:
            is_Atom = False

            def __init__(self, *args):
                self.args = args

            @property
            def func(self):
                def construct(*args):
                    events.append(
                        tuple(
                            value.value if isinstance(value, Leaf) else value
                            for value in args
                        )
                    )
                    return tuple(
                        value.value if isinstance(value, Leaf) else value
                        for value in args
                    )

                return construct

        def tree(value):
            return (
                Node(*(tree(child) for child in value))
                if isinstance(value, tuple)
                else Leaf(value)
            )

        return owner(root).rebuild(tree(shape)), events

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "expression",
    ["rebuild()", "rebuild(1,2)", "rebuild(1,expr=2)", "rebuild(unexpected=1)"],
)
def test_binding_errors(expression):
    def run(root):
        with pytest.raises(TypeError) as raised:
            eval(expression, {"rebuild": owner(root).rebuild})
        return str(raised.value)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", [None, 3, [], object()])
def test_missing_atom_attribute_matches_reference(value):
    def run(root):
        with pytest.raises(AttributeError) as raised:
            owner(root).rebuild(value)
        return str(raised.value)

    assert run("sympy_bela") == run("sympy")


def test_recursive_cycles_raise_instead_of_overflowing_native_stack():
    for root in ("sympy_bela", "sympy"):

        class Node:
            is_Atom = False
            func = tuple

        node = Node()
        node.args = (node,)
        with pytest.raises(RecursionError):
            owner(root).rebuild(node)
