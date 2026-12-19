"""Plain multiset labels are text, not expressions to parse while sorting."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "values",
    [
        [],
        ["b", "a", "a", "c"],
        ["10", "2", "-1", "0"],
        ["a+b", "a", "a**2", "foo(", "", "None", "False"],
        ["α", "é", "a", "😀", "Z"],
    ],
)
def test_plain_strings_match_sympy_without_parsing(values):
    expected = list(sympy.ordered(values))
    assert list(sympy_bela.ordered(iter(values))) == expected
    assert list(sympy_bela.ordered(values, keys=lambda _: 0)) == expected
    assert list(sympy_bela.ordered(values, keys=len)) == list(
        sympy.ordered(values, keys=len)
    )


def test_equal_string_labels_keep_object_identity_and_stable_order():
    # Build distinct objects deliberately: interning literals would hide
    # a sort implementation that replaced labels with equal new objects.
    parts = ["label", "_same"]
    first = "".join(parts)
    second = "".join(parts)
    assert first == second and first is not second
    values = [second, first]
    result = list(sympy_bela.ordered(values))
    assert result[0] is second and result[1] is first
