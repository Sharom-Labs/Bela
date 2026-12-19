"""Publication failures still compare genuine native owners, never skip cases."""

import pytest
from sympy_bela import _sympy_bela

from just.native import _native_cases, native_parity


def fixture_case():
    return next(case for case in _native_cases.CASES if case[0] == "_find_coords")


@pytest.mark.parametrize(
    "message",
    [
        "cannot export a natively created dict with a 'CoordSystem' key",
        "cannot export a natively created set with a 'CoordSystem' element",
    ],
)
def test_deferred_owner_publication_is_observed_not_skipped(monkeypatch, message):
    operation, args, kwargs = fixture_case()
    expected = native_parity.case_outcomes(operation, args, kwargs)
    assert expected is not None
    original = _sympy_bela._native_call_as_c
    attempts = []

    def boundary(name, *positional, **keywords):
        if name == "_obj_fixture_call":
            options = positional[1] if len(positional) > 1 else keywords
            attempts.append(options)
            if options.get("observe"):
                raise TypeError(message)
        return original(name, *positional, **keywords)

    monkeypatch.setattr(_sympy_bela, "_native_call_as_c", boundary)
    actual = native_parity.case_outcomes(operation, args, kwargs)
    assert actual == expected
    assert attempts == [{"observe": True}, {"observe_all": True}]


def test_unrelated_type_error_is_not_observed_or_hidden(monkeypatch):
    operation, args, kwargs = fixture_case()
    original = _sympy_bela._native_call_as_c

    def boundary(name, *positional, **keywords):
        if name == "_obj_fixture_call":
            raise TypeError("unexpected mathematical failure")
        return original(name, *positional, **keywords)

    monkeypatch.setattr(_sympy_bela, "_native_call_as_c", boundary)
    with pytest.raises(TypeError, match="^unexpected mathematical failure$"):
        native_parity.case_outcomes(operation, args, kwargs)


def test_runtime_object_result_is_observed_without_python_publication():
    case = next(
        case
        for case in _native_cases.CASES
        if case[0] == "EllipticCurvePoint.point_at_infinity"
    )
    assert native_parity.case_outcomes(*case) == ("O", "O")
