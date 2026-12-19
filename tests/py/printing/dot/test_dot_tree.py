"""dotprint and its helpers, and tree, against SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _exprs(M):
    x, y = M.symbols("x y")
    A, B = M.MatrixSymbol("A", 3, 3), M.MatrixSymbol("B", 3, 3)
    return {
        "symbol": x,
        "add": x + 2,
        "nested": x + x * y,
        "pow": x**x,
        "func": M.sin(x) * M.exp(y) / 3,
        "float": M.Float(2),
        "basic": M.Basic(M.S(1), M.S(2)),
        "matadd": A + B,
        "tuple": M.Tuple(x, (y, 1)),
    }


NAMES = sorted(_exprs(sympy))


def _dot(M):
    return import_module(M.__name__ + ".printing.dot")


def _same(fn):
    assert fn(sympy_bela) == fn(sympy)


@pytest.mark.parametrize("name", NAMES)
@pytest.mark.parametrize(
    "kw",
    [
        {},
        {"repeat": False},
        {"maxdepth": 1},
        {"maxdepth": -1},
        {"repeat": False, "maxdepth": 1},
        {"repeat": False, "maxdepth": -1},
        {"size": "8,8"},
        {"labelfunc": "srepr"},
    ],
)
def test_dotprint(name, kw):
    def run(M):
        k = dict(kw)
        if k.get("labelfunc") == "srepr":
            k["labelfunc"] = M.srepr
        return M.dotprint(_exprs(M)[name], **k)

    _same(run)


@pytest.mark.parametrize("name", NAMES)
def test_dot_helpers(name):
    def run(M):
        d, e = _dot(M), _exprs(M)[name]
        return (
            d.purestr(e),
            d.purestr(e, with_args=True),
            d.styleof(e),
            d.dotnode(e),
            d.dotnode(e, repeat=False, pos=(1, 0)),
            sorted(d.dotedges(e)),
            sorted(d.dotedges(e, repeat=False)),
            d.attrprint({"b": 1, "a": "x"}, delimiter="; "),
        )

    _same(run)


def _tree_exprs(M):
    exprs = _exprs(M)
    # tree(A + B, assumptions=False) is asserted verbatim by the guarded
    # upstream test_tree.py::test_print_tree_MatAdd_noassumptions.
    del exprs["matadd"]
    exprs["add-positive"] = M.Symbol("x", positive=True) + 1
    return exprs


@pytest.mark.parametrize("name", sorted(_tree_exprs(sympy)))
def test_tree(name):
    def run(M):
        t = import_module(M.__name__ + ".printing.tree")
        e = _tree_exprs(M)[name]
        return t.tree(e, assumptions=False), t.print_node(e, assumptions=False)

    _same(run)


@pytest.mark.xfail(
    raises=AttributeError,
    strict=True,
    reason="known bug: tree(..., assumptions=True) raises "
    "\"'One' object has no attribute '_assumptions'\"",
)
def test_tree_with_assumptions():
    def run(M):
        t = import_module(M.__name__ + ".printing.tree")
        return t.tree(M.Symbol("x", positive=True) + 1, True)

    _same(run)


@pytest.mark.parametrize(
    "values",
    [
        [],
        (),
        None,
        False,
        0,
        ["a", "b1\nb2", "c"],
        ["a\n\nb"],
        ("first", "last\nline\n"),
        "abc",
        [1],
        [True],
    ],
)
def test_pprint_nodes(values):
    def run(M):
        fn = import_module(M.__name__ + ".printing.tree").pprint_nodes
        try:
            return "ok", fn(values)
        except (TypeError, AttributeError) as error:
            return type(error).__name__, str(error)

    _same(run)


def test_dot_calls_and_foreign_exception_identity():
    from sympy_bela.sympy.printing.dot import dotprint

    calls = []
    error = RuntimeError("same callback exception")

    def label(x):
        calls.append(x)
        raise error

    with pytest.raises(RuntimeError) as caught:
        dotprint(sympy_bela.Symbol("x"), labelfunc=label)
    assert caught.value is error
    assert calls == [sympy_bela.Symbol("x")]


def test_large_dot_position_and_primitive_type_errors():
    from sympy.printing.dot import dotnode as reference
    from sympy_bela.sympy.printing.dot import attrprint, dotnode

    assert dotnode(sympy_bela.Symbol("x"), pos=(1 << 63,)) == reference(
        sympy.Symbol("x"), pos=(1 << 63,)
    )
    with pytest.raises(TypeError):
        attrprint({}, None)
