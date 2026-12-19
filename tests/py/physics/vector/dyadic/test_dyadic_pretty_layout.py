"""#28736: scalar pictures and dyadic bases share a two-dimensional baseline."""

import pytest
import sympy_bela.sympy as m
from sympy_bela.sympy.physics.vector import Dyadic, ReferenceFrame, vpprint

# Independent scalar blocks: rows and the row of the multiplication baseline.
# Embedding each block in a rectangular cell must not put the basis below it.
COEFFICIENTS = [
    ("a/b", ["a", "-", "b"], 1),
    ("-a/b", ["a", "-", "b"], 1),
    ("a**2", [" 2", "a "], 1),
    ("-a**2", [" 2", "a "], 1),
    ("(a+b)/c", ["a + b", "-----", "  c  "], 1),
]


def _cell(rows, baseline, unit, prefix):
    width = max(map(len, rows))
    return [
        (prefix if i == baseline else " " * len(prefix))
        + row.ljust(width)
        + (" " + unit if i == baseline else " " * (len(unit) + 1))
        for i, row in enumerate(rows)
    ]


@pytest.mark.parametrize("unicode", [False, True])
@pytest.mark.parametrize("code,rows,baseline", COEFFICIENTS)
@pytest.mark.parametrize("followup", [False, True])
def test_scalar_blocks_align_with_the_dyadic_baseline(
    unicode, code, rows, baseline, followup
):
    a, b, c = m.symbols("a b c")
    n = ReferenceFrame("N")
    coefficient = eval(code, {}, {"a": a, "b": b, "c": c})
    dyadic = coefficient * (n.x | n.y)
    bar = "⊗" if unicode else "|"
    if unicode:
        rows = [r.replace("-", "─") for r in rows]
    prefix = "- " if code.startswith("-") else ""
    expected = _cell(rows, baseline, f"n_x{bar}n_y", prefix)
    if followup:
        dyadic += n.z | n.x
        suffix = f" + n_z{bar}n_x"
        expected = [
            line + (suffix if i == baseline else " " * len(suffix))
            for i, line in enumerate(expected)
        ]
    assert vpprint(dyadic, use_unicode=unicode, wrap_line=False) == "\n".join(expected)


@pytest.mark.parametrize("unicode", [False, True])
def test_zero_and_unit_dyadics_keep_their_simple_forms(unicode):
    n = ReferenceFrame("N")
    bar = "⊗" if unicode else "|"
    assert vpprint(Dyadic([]), use_unicode=unicode) == "0"
    assert vpprint(n.x | n.y, use_unicode=unicode) == f"n_x{bar}n_y"
    assert vpprint(-(n.x | n.y), use_unicode=unicode) == f"- n_x{bar}n_y"


def test_custom_scalar_printer_picture_baseline_is_preserved():
    from sympy_bela.sympy.printing.pretty.pretty import PrettyPrinter
    from sympy_bela.sympy.printing.pretty.pretty_symbology import pretty_use_unicode
    from sympy_bela.sympy.printing.pretty.stringpict import prettyForm

    class Custom(PrettyPrinter):
        def _print_Symbol(self, expression):
            if expression.name == "a":
                return prettyForm("TOP\nBOT", baseline=1)
            return super()._print_Symbol(expression)

    n = ReferenceFrame("N")
    a = m.Symbol("a")
    printer = Custom({"use_unicode": False})
    previous = pretty_use_unicode(False)
    try:
        assert printer.doprint(a * (n.x | n.y)) == "TOP        \nBOT n_x|n_y"
        assert printer.doprint(-a * (n.x | n.y)) == "  TOP        \n- BOT n_x|n_y"
    finally:
        pretty_use_unicode(previous)
