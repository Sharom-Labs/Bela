"""Dense Hensel lifting (dup_zz_hensel_lift) retains branch-dependent
precision arithmetic."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def normalize(value):
    if isinstance(value, (list, tuple)):
        return tuple(normalize(item) for item in value)
    if isinstance(value, float):
        return "float", value.hex()
    return type(value).__name__, str(value)


def outcome(module, precision, count, *, ring=False):
    factors = [[1, -1], [1, 1]][:count]
    polynomial = [1, 0, -1]
    try:
        if ring:
            constructor = importlib.import_module(module.__name__ + ".polys.rings").ring
            parent, generator = constructor("x", module.ZZ)
            result = parent.dup_zz_hensel_lift(
                5, generator**2 - 1, [generator - 1, generator + 1][:count], precision
            )
            return "ok", tuple(
                tuple((normalize(key), normalize(coef)) for key, coef in item.items())
                for item in result
            )
        function = importlib.import_module(
            module.__name__ + ".polys.factortools"
        ).dup_zz_hensel_lift
        result = function(5, polynomial, factors, precision, module.ZZ)
        return "ok", normalize(result)
    except Exception as error:  # noqa: BLE001 - compare public exception protocols
        return type(error).__name__, str(error)


@pytest.mark.parametrize("count", [1, 2])
@pytest.mark.parametrize("precision", [-(10**30), -2, -1, 0, 1, 2, 1.5, 0.5, -0.5, 0.0])
def test_nonempty_precision_matches_reference(count, precision):
    assert outcome(sympy_bela, precision, count) == outcome(sympy, precision, count)


@pytest.mark.parametrize(
    "precision", [-(10**30), -1, 0, 1, 1.5, float("nan"), float("inf")]
)
def test_empty_factor_error_order_matches_reference(precision):
    # The old implementation panicked for this malformed input; run only
    # after the fixed extension has been rebuilt, not in the baseline probe.
    assert outcome(sympy_bela, precision, 0) == outcome(sympy, precision, 0)


@pytest.mark.parametrize("precision", [float("nan"), float("inf"), "bad", None, [], ()])
def test_nonempty_logarithm_failures_match_reference(precision):
    assert outcome(sympy_bela, precision, 2) == outcome(sympy, precision, 2)


@pytest.mark.parametrize("count", [0, 1, 2])
@pytest.mark.parametrize("precision", [-1, 0, 1, 1.5])
def test_ring_precision_and_error_protocol(count, precision):
    assert outcome(sympy_bela, precision, count, ring=True) == outcome(
        sympy, precision, count, ring=True
    )


@pytest.mark.parametrize("precision", [1, 2, 5])
@pytest.mark.parametrize(
    "polynomial,factors",
    [
        ([569, 4551, -1146, 1709, -3], [[1, 1], [1, -1], [1, -1, 2]]),
        ([8, -24, 24, -7], [[1, 2], [1, 0, -2]]),
        ([1, 0, 0, 0, -1], [[1, -1], [1, -2], [1, 2], [1, 1]]),
    ],
)
def test_nonempty_ordinary_lifting_controls(polynomial, factors, precision):
    def run(module):
        function = importlib.import_module(
            module.__name__ + ".polys.factortools"
        ).dup_zz_hensel_lift
        return normalize(function(5, polynomial, factors, precision, module.ZZ))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("polynomial", [[], [0], [0, 1]])
@pytest.mark.parametrize("precision", [-(10**30), 0.0])
def test_nonempty_zero_ground_multiplier_skips_truncation(polynomial, precision):
    def run(module):
        function = importlib.import_module(
            module.__name__ + ".polys.factortools"
        ).dup_zz_hensel_lift
        return normalize(function(5, polynomial, [[1]], precision, module.ZZ))

    assert run(sympy_bela) == run(sympy)
