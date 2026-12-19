"""Engine-built Dicts keep view order independently of canonical Basic.args."""

import importlib

import pytest


def make_system(package, reverse=False):
    module = importlib.import_module(f"{package}.physics.units.dimensions")
    length, time, velocity = [
        module.Dimension(name) for name in ("length", "time", "velocity")
    ]
    rules = [
        (velocity, {time: -1, length: 1}),
        (time, {time: 1}),
        (length, {length: 1}),
    ]
    if reverse:
        rules.reverse()
    return module.DimensionSystem((length, time), (velocity,), dict(rules)), velocity


def views(d):
    return (
        [str(key) for key in d],
        [str(key) for key in d.keys()],  # noqa: SIM118 - explicitly test the keys view
        [(str(key), str(value)) for key, value in d.items()],
        [str(value) for value in d.values()],
        str(d.args),
        str(d),
    )


@pytest.mark.parametrize("reverse", [False, True])
def test_dependency_dict_views_match_sympy(reverse):
    ours, velocity = make_system("sympy_bela", reverse)
    reference, reference_velocity = make_system("sympy", reverse)
    actual, expected = ours.dimensional_dependencies, reference.dimensional_dependencies
    assert views(actual) == views(expected)
    assert views(actual[velocity]) == views(expected[reference_velocity])


def test_equal_engine_dicts_do_not_overwrite_each_others_view_order():
    first, _ = make_system("sympy_bela")
    second, _ = make_system("sympy_bela", reverse=True)
    a, b = first.dimensional_dependencies, second.dimensional_dependencies
    assert a == b
    assert hash(a) == hash(b)
    assert a.args == b.args
    assert [str(key) for key in a] == [
        "Dimension(velocity)",
        "Dimension(time)",
        "Dimension(length)",
    ]
    assert [str(key) for key in b] == [
        "Dimension(length)",
        "Dimension(time)",
        "Dimension(velocity)",
    ]
