"""TableForm's str and LaTeX against SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _tables(M):
    TableForm = import_module(M.__name__ + ".printing.tableform").TableForm
    x = M.Symbol("x")
    d = [[1, 100], [100, 1]]
    groups = [["Group A", "Group B", "Group C"], ["y1", "y2"]]

    def fmt(v, i, j):
        return None if i else f"<{v}>"

    return [
        lambda: TableForm([["a", "b"], ["c", "d"], ["e", 0]], headings="automatic"),
        lambda: TableForm(
            [["a", "b"], ["c", "d"], ["e", 0]], headings="automatic", wipe_zeros=False
        ),
        lambda: TableForm(
            [[x**2, "b"], ["c", x**2], ["e", "f"]], headings=("automatic", None)
        ),
        lambda: TableForm([[5, 7], [4, 2], [10, 3]], headings=groups),
        lambda: TableForm(
            [[5, 7], [4, 2], [10, 3]], headings=groups, alignments="right"
        ),
        lambda: TableForm(
            [[5, 7], [4, 2], [10, 3]], headings=groups, alignments="middle"
        ),
        lambda: TableForm(d, headings=(("xxx", "x"), None), alignments="clr"),
        lambda: TableForm(d, headings=(("xxx", "x"), None), alignments="cc"),
        lambda: TableForm(d, alignments="clr"),
        lambda: TableForm(d, alignments=["<", "^"]),
        lambda: TableForm([[None, "-", 2], [1]], pad="?"),
        lambda: TableForm([[None, "-", 2], [1]]),
        lambda: TableForm(
            M.Matrix([[1, 0], [x, M.sqrt(2)]]), headings=(None, "automatic")
        ),
        lambda: TableForm(
            [[0, x**3], ["c", M.S.One / 4], [M.sqrt(x), M.sin(x**2)]],
            headings=("automatic", "automatic"),
            formats=["%s", fmt],
        ),
        lambda: TableForm([[1, 2], [3, 4]], headings=[1, 2, 3]),
        lambda: TableForm([[1, None], [0]]),
        lambda: TableForm([[1, None], [0]], headings="automatic"),
        lambda: TableForm([[1, None], [0]], pad="?", alignments="center"),
    ]


def _run(M, i, how):
    try:
        t = _tables(M)[i]()
        return str(t) if how == "str" else M.latex(t)
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        return type(ex).__name__, str(ex)


# The str of these tables is asserted verbatim by the guarded upstream
# test_tableform.py::test_TableForm.
_UPSTREAM_STR = {0, 1, 2, 3, 4, 6, 10}


@pytest.mark.parametrize(
    ("how", "i"),
    [
        (how, i)
        for how in ["str", "latex"]
        for i in range(len(_tables(sympy)))
        if not (how == "str" and i in _UPSTREAM_STR)
    ],
)
def test_tableform(how, i):
    assert _run(sympy_bela, i, how) == _run(sympy, i, how)


@pytest.mark.parametrize(
    "options", [{}, {"headings": "automatic"}, {"pad": "?", "alignments": "center"}]
)
def test_tableform_mutates_input_like_sympy(options):
    # SymPy pads short rows of the caller's list in place; match it.
    from sympy.printing.tableform import TableForm as Reference
    from sympy_bela.sympy.printing.tableform import TableForm

    left, right = [[1, None], [0]], [[1, None], [0]]
    TableForm(left, **options)
    Reference(right, **options)
    assert [[str(x) for x in row] for row in left] == [
        [str(x) for x in row] for row in right
    ]


def test_tableform_format_callback_order():
    from sympy_bela.sympy.printing.tableform import TableForm

    calls = []

    def fmt(value, row, col):
        calls.append((value, row, col))

    table = TableForm([[1], [2]], formats=[fmt])
    sympy_bela.latex(table)
    assert calls == [(sympy_bela.Integer(1), 0, 0), (sympy_bela.Integer(2), 1, 0)]


def test_ragged_table_padding_mutates_the_original_rows():
    from sympy_bela.sympy.printing.tableform import TableForm

    data = [list("." * i) for i in range(1, 4)]
    table = TableForm(data, headings="automatic")
    assert [len(row) for row in data] == [3, 3, 3]
    assert str(table) == "  | 1 2 3\n---------\n1 | .    \n2 | . .  \n3 | . . ."
