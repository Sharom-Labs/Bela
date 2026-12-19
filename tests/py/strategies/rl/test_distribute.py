"""Constructor callbacks, live lexical cells, slices, and one-step distribution."""

import importlib

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.rl")


@pytest.mark.parametrize("position", [0, 1, 2])
@pytest.mark.parametrize("children", [(), (1,), (1, 2)])
def test_only_first_matching_node_is_distributed(position, children):
    def run(root):
        class A:
            def __init__(self, *args):
                self.args = args

        class B:
            def __init__(self, *args):
                self.args = args

        expr = A(*(tuple(range(position)) + (B(*children), B(8, 9), 7)))
        result = owner(root).distribute(A, B)(expr)
        assert isinstance(result, B)
        return [
            tuple(value.args[:position])
            + (value.args[position],)
            + tuple("B" if isinstance(x, B) else x for x in value.args[position + 1 :])
            for value in result.args
        ]

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize(
    "expression",
    [
        "distribute()",
        "distribute(1)",
        "distribute(1,2,3)",
        "distribute(1,2,A=3)",
        "distribute(A=1, unknown=2)",
    ],
)
def test_factory_binding(expression):
    def run(root):
        with pytest.raises(TypeError) as raised:
            eval(expression, {"distribute": owner(root).distribute})
        return str(raised.value)

    assert run("sympy_bela") == run("sympy")
