"""Minimize retains results and the definition-time objective, with live min lookup."""

import importlib
import inspect

import pytest


def owner(root):
    return importlib.import_module(root + ".strategies.core")


@pytest.mark.parametrize("value", [-7, -1, 0, 1, 4, 11])
@pytest.mark.parametrize("reverse", [False, True])
def test_numeric(value, reverse):
    def run(root):
        kwargs = {"objective": lambda value: -value} if reverse else {}
        return owner(root).minimize(
            lambda expr: expr + 1, lambda expr: expr - 1, **kwargs
        )(value)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("objective", [None, 1, lambda value: value])
def test_empty_rules(objective):
    messages = []
    for root in ("sympy_bela", "sympy"):
        function = owner(root).minimize(objective=objective)
        with pytest.raises(ValueError) as caught:
            function(object())
        messages.append(str(caught.value))
    assert messages[0] == messages[1]


def test_stable_ties_keep_first_result_identity():
    for root in ("sympy_bela", "sympy"):
        first, second = object(), object()
        function = owner(root).minimize(
            lambda expr, first=first: first,
            lambda expr, second=second: second,
            objective=lambda value: 0,
        )
        assert function(object()) is first


@pytest.mark.parametrize("objective", [None, 1])
def test_objective_validation_is_deferred(objective):
    for root in ("sympy_bela", "sympy"):
        function = owner(root).minimize(lambda value: value, objective=objective)
        if objective is None:
            assert function(3) == 3
        else:
            with pytest.raises(TypeError):
                function(3)


def test_rule_validation_is_deferred():
    for root in ("sympy_bela", "sympy"):
        function = owner(root).minimize(1)
        with pytest.raises(TypeError) as caught:
            function(object())
        assert str(caught.value) == "'int' object is not callable"


def test_binding_error_names():
    messages = []
    for root in ("sympy_bela", "sympy"):
        with pytest.raises(TypeError) as caught:
            owner(root).minimize(unexpected=1)
        messages.append(str(caught.value))
    assert messages[0] == messages[1]


def test_native_functions_install_beyond_the_second_trampoline_bank():
    import sympy_bela._sympy_bela as native
    from sympy_bela.sympy.physics.mechanics.wrapping_geometry import WrappingGeometryBase

    indices = {name: index for index, (name, _, _) in enumerate(native._native_ops())}
    for name in (
        "WrappingGeometryBase.geodesic_end_vectors",
        "WrappingGeometryBase.__repr__",
    ):
        assert indices[name] >= 8192

    class Receiver(WrappingGeometryBase):
        point = None

        def point_on_surface(self, point):
            return None

        def geodesic_length(self, first, second):
            return None

        def geodesic_end_vectors(self, first, second):
            return None

    receiver = Receiver()
    assert WrappingGeometryBase.geodesic_end_vectors(receiver, None, None) is None
    assert WrappingGeometryBase.__repr__(receiver) == "Receiver()"
    assert not inspect.isfunction(owner("sympy_bela").minimize)
