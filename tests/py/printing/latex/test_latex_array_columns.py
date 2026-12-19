"""Nested TeX alignments must declare the columns that they actually contain."""

import math
import re
from collections import Counter

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.latex import LatexPrinter

SHAPES = [(11,), (2, 11), (3, 2), (2, 3, 4), (2, 3, 2, 4), (2, 3, 2, 3, 4), (1, 2, 3)]
CLASSES = [
    "ImmutableDenseNDimArray",
    "MutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableSparseNDimArray",
]


def inspect_alignment(tex):
    """Parse only integer array alignments, checking arity at every depth.

    This is an independent rejecting syntax checker, not a symbolic printer.
    It also records row/column counts and the row-major scalar leaf sequence.
    """
    source = tex.removeprefix("$").removesuffix("$")
    tokens = re.findall(
        r"\\left[\[(]|\\right[\])]|\\begin\{array\}\{c*\}|\\end\{array\}|\\\\|&|[0-9]+",
        source,
    )
    assert "".join(tokens) == "".join(source.split()), tex
    position = 0
    blocks = Counter()
    leaves = []

    def take():
        nonlocal position
        assert position < len(tokens), tex
        token = tokens[position]
        position += 1
        return token

    def item():
        token = take()
        if token.startswith(r"\left"):
            item()
            assert take() == (r"\right]" if token.endswith("[") else r"\right)"), tex
            return
        if token.isdecimal():
            leaves.append(int(token))
            return
        match = re.fullmatch(r"\\begin\{array\}\{(c*)\}", token)
        assert match is not None, (token, tex)
        columns = len(match[1])
        rows = 0
        while True:
            cells = 1
            item()
            separator = take()
            while separator == "&":
                cells += 1
                item()
                separator = take()
            assert cells == columns, (cells, columns, tex)
            rows += 1
            if separator == r"\end{array}":
                break
            assert separator == r"\\", tex
        blocks[rows, columns] += 1

    item()
    assert position == len(tokens), tex
    return blocks, leaves


@pytest.mark.parametrize("cls", CLASSES)
@pytest.mark.parametrize("shape", SHAPES)
@pytest.mark.parametrize("delimiter", ["[", "(", None])
@pytest.mark.parametrize("mode", ["plain", "inline"])
def test_every_nested_alignment_matches_its_shape(cls, shape, delimiter, mode):
    size = math.prod(shape)
    array = getattr(sympy_bela, cls)(range(size), shape)
    rendered = sympy_bela.latex(array, mat_str="array", mat_delim=delimiter, mode=mode)
    blocks, leaves = inspect_alignment(rendered)
    expected = Counter()
    # Each adjacent pair of axes defines a matrix; an unpaired outer axis
    # defines a single row. Count each pair's multiplicity from outer axes.
    for column_axis in range(len(shape) - 1, -1, -2):
        rows = shape[column_axis - 1] if column_axis else 1
        columns = shape[column_axis]
        multiplicity = math.prod(shape[: max(column_axis - 1, 0)])
        expected[rows, columns] += multiplicity
    assert blocks == expected
    assert leaves == list(range(size))


def test_exact_live_reference_underdeclares_columns():
    old = sympy.latex(sympy.Array(range(6), (2, 3)), mat_str="array")
    assert old == r"\left[\begin{array}{cc}0 & 1 & 2\\3 & 4 & 5\end{array}\right]"
    correct = sympy_bela.latex(sympy_bela.Array(range(6), (2, 3)), mat_str="array")
    assert correct == r"\left[\begin{array}{ccc}0 & 1 & 2\\3 & 4 & 5\end{array}\right]"
    with pytest.raises(AssertionError):
        inspect_alignment(old)
    assert inspect_alignment(correct) == (Counter({(2, 3): 1}), list(range(6)))


def test_reject_unknown_syntax_in_alignment_certificate():
    with pytest.raises(AssertionError):
        inspect_alignment(r"\begin{array}{c}\sin{1}\end{array}")


def test_custom_element_printer_and_errors_are_preserved():
    class Tagged(LatexPrinter):
        def _print_Integer(self, expr):
            return f"v{expr}"

    array = sympy_bela.Array(range(6), (2, 3))
    assert Tagged({"mat_str": "array"}).doprint(array) == (
        r"\left[\begin{array}{ccc}v0 & v1 & v2\\v3 & v4 & v5\end{array}\right]"
    )

    class Broken(LatexPrinter):
        def _print_Integer(self, expr):
            raise RuntimeError("array leaf witness")

    with pytest.raises(RuntimeError, match="^array leaf witness$"):
        Broken({"mat_str": "array"}).doprint(array)


def test_rank_zero_and_existing_empty_output_are_unchanged():
    assert sympy_bela.latex(sympy_bela.Array(3), mat_str="array") == "3"
    assert sympy_bela.latex(sympy_bela.Array([], (0, 3)), mat_str="array") == ""


def test_array_exact_strings():
    # From SymPy master's test_Array (#30872); its first two asserts are the
    # guarded upstream test_latex.py::test_Array.
    latex, Array = sympy_bela.latex, sympy_bela.Array
    arr = Array(range(22), (2, 11))
    assert (
        latex(arr) == r"\left[\begin{array}{ccccccccccc}"
        r"0 & 1 & 2 & 3 & 4 & 5 & 6 & 7 & 8 & 9 & 10\\"
        r"11 & 12 & 13 & 14 & 15 & 16 & 17 & 18 & 19 & 20 & 21\end{array}\right]"
    )

    arr = Array(range(6), (3, 2))
    assert (
        latex(arr, mat_str="array")
        == r"\left[\begin{array}{cc}0 & 1\\2 & 3\\4 & 5\end{array}\right]"
    )

    arr = Array(range(12), (2, 2, 3))
    assert (
        latex(arr, mat_str="array") == r"\left[\begin{array}{cc}"
        r"\left[\begin{array}{ccc}0 & 1 & 2\\3 & 4 & 5\end{array}\right] & "
        r"\left[\begin{array}{ccc}6 & 7 & 8\\9 & 10 & 11\end{array}\right]"
        r"\end{array}\right]"
    )
