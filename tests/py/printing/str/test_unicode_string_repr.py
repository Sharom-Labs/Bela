"""The shared repr classifier must preserve public Symbol srepr conventions."""

import pytest
import sympy as reference
import sympy_bela.sympy as native


@pytest.mark.parametrize(
    "name",
    [
        "",
        "a'b",
        'a"b',
        "a'\"b",
        "a\\b",
        "a\0b",
        "a\n\t\rb",
        "\x85",
        "\xa0",
        "\xad",
        "x\u0301",
        "x\u200d",
        "\u2028\u2029",
        "\ue000",
        "\U000f0000",
        "\U0010ffff",
        "漢字",
        "🙂",
        "👩\u200d💻",
        "\U0001ccd6",
        "\U0002ebf0",
    ],
)
def test_symbol_srepr_uses_host_unicode_printability(name):
    assert native.srepr(native.Symbol(name)) == reference.srepr(reference.Symbol(name))


def test_srepr_escapes_a_non_ascii_control_in_a_python_container():
    assert native.srepr(["f\x85g", "漢字"]) == r"['f\x85g', '漢字']"
