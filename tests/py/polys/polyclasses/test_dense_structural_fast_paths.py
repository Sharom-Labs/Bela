"""Borrowed dense views use the shared kernels' structural rules."""

import copy

import pytest
import sympy
import sympy.polys.densebasic as reference
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.densebasic as native


def nest(value, levels):
    for _ in range(levels):
        value = [value]
    return value


def outcome(function, args, keywords=None):
    try:
        result = function(*args, **(keywords or {}))
    except Exception as error:  # noqa: BLE001 - compare live exception protocols
        return "raise", type(error).__name__, str(error)
    return "value", type(result).__name__, repr(result)


@pytest.mark.parametrize("u", [0, 1, 2, 4, 64, 65])
@pytest.mark.parametrize("leaf", [[], [0], [1], [1, 2], (), (1,), [2**100]])
@pytest.mark.parametrize(
    "name", ["dmp_zero_p", "dmp_ground_p", "dmp_ground_LC", "dmp_ground_TC"]
)
def test_structural_values_and_keyword_fallback(name, u, leaf):
    f = nest(leaf, u)
    if name == "dmp_zero_p":
        sargs, rargs, names = [f, u], [f, u], ["f", "u"]
    elif name == "dmp_ground_p":
        sargs, rargs, names = [f, None, u], [f, None, u], ["f", "c", "u"]
    else:
        sargs, rargs, names = [f, u, sympy.ZZ], [f, u, sympy_bela.ZZ], ["f", "u", "K"]
    expected = outcome(getattr(reference, name), sargs)
    assert outcome(getattr(native, name), rargs) == expected
    assert outcome(getattr(native, name), [], dict(zip(names, rargs))) == expected


@pytest.mark.parametrize("u", [-2, -1, 0, 1, 3, 64, 65])
@pytest.mark.parametrize("c", [0, 1, 2**100, None, False, True, 0.5, [], [1], (1,)])
def test_constructors(c, u):
    assert outcome(native.dmp_zero, [u]) == outcome(reference.dmp_zero, [u])
    expected = outcome(reference.dmp_ground, [c, u])
    assert outcome(native.dmp_ground, [c, u]) == expected
    assert outcome(native.dmp_ground, [], {"c": c, "u": u}) == expected


@pytest.mark.parametrize("u", [0, 1, 3])
@pytest.mark.parametrize("leaf", [[], [1], [1, 2]])
@pytest.mark.parametrize("c", [None, 0, 1, 2, False, True])
def test_ground_p_explicit_coefficient_fallback(u, leaf, c):
    args = [nest(leaf, u), c, u]
    assert outcome(native.dmp_ground_p, args) == outcome(reference.dmp_ground_p, args)


def test_ground_constructor_keeps_a_list_coefficient():
    coefficient = [1, 2]
    assert native.dmp_ground(coefficient, 2)[0][0][0] is coefficient


@pytest.mark.parametrize("name", ["dmp_zero_p", "dmp_ground_p"])
def test_tuple_traversal(name):
    for f, u in [(([],), 1), ((([],),), 2), (([1, 2],), 1)]:
        args = [f, u] if name == "dmp_zero_p" else [f, None, u]
        assert outcome(getattr(native, name), args) == outcome(
            getattr(reference, name), args
        )


@pytest.mark.parametrize(
    "name,args",
    [
        ("dmp_zero_p", [[], 1.5]),
        ("dmp_zero_p", [[], 2**31]),
        ("dmp_zero_p", [[], 2**100]),
        ("dmp_zero", [2**100]),
        ("dmp_ground", [1, 2**100]),
        ("dmp_zero", [1.5]),
        ("dmp_ground", [1, 1.5]),
        ("dmp_ground_p", [[1], None, 1.5]),
        ("dmp_ground_LC", [[[1]], 1.5, "domain"]),
    ],
)
def test_invalid_levels_do_not_enter_borrowed_views(name, args):
    # Preserve the existing generic path's errors, also under keywords.
    function = getattr(native, name)
    import inspect

    names = list(inspect.signature(function).parameters)
    assert outcome(function, copy.deepcopy(args)) == outcome(
        function, [], dict(zip(names, copy.deepcopy(args)))
    )
