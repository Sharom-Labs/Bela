"""lpmin, lpmax, linprog, _simplex and _primal_dual, compared with SymPy."""

import importlib
import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected


def run(m, case):
    sx = importlib.import_module(m.__name__ + ".solvers.simplex")
    ns = {
        k: getattr(sx, k)
        for k in ("lpmin", "lpmax", "linprog", "_simplex", "_primal_dual", "_lp")
    }
    ns.update(Eq=m.Eq, Rational=m.Rational, S=m.S, sqrt=m.sqrt, Matrix=m.Matrix)
    ns.update(
        zip(
            ("x", "y", "z", "x1", "x2", "x3", "x4"),
            m.symbols("x y z x1 x2 x3 x4"),
            strict=True,
        )
    )
    try:
        v = eval(case, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return structure(m, v)


def structure(m, v):
    if isinstance(v, (list, tuple)):
        return (type(v).__name__, [structure(m, x) for x in v])
    if isinstance(v, dict):
        return [(m.srepr(k), m.srepr(w)) for k, w in v.items()]
    if v is None or isinstance(v, (bool, int)):
        return v
    return m.srepr(v)


CASES = [
    "lpmax(-x - y - 5*z, [y + 2*z <= 3, -x - 3*z <= -2, 2*x + y + 7*z <= 5, x >= 0, y >= 0, z >= 0])",
    (
        "lpmax(x1 - 2*x2 - 3*x3 - x4, [x1 - x2 - 2*x3 - x4 <= 4, 2*x1 + x3 - 4*x4 <= 2,"
        " -2*x1 + x2 + x4 <= 1, x1 >= 0, x2 >= 0, x3 >= 0, x4 >= 0])"
    ),
    (
        "lpmax(-x - y - 5*z, [x - y + 2.0*z <= -4, -x + 2*y - 3.0*z <= 8, 2*x + y - 7*z <= 10,"
        " x >= 0, y >= 0, z >= 0])"
    ),
    "lpmax(-x - y - 5*z, [x - y + sqrt(2)*z <= -4])",
    "lpmax(x, [x >= 0])",
    "lpmax(x, [x >= 0, x <= -1])",
    "lpmax(x, [x > 0])",
    "lpmax(x, [Eq(x, y), Eq(y, z), z <= 3])",
    "lpmin(x, [y >= 1, x >= y + z, x >= 0, z >= 0])",
    (
        "lpmin(9*x2 - 8*x3 + 3*x4 + 6, [5*x2 - 2*x3 <= 0, -x1 - 8*x2 + 9*x3 <= -3,"
        " 10*x1 - x2 + 9*x4 <= -4, x1 >= 0, x2 >= 0, x3 >= 0, x4 >= 0])"
    ),
    "_simplex([[1, 1], [-1, 1], [0, 1], [-1, 0]], [5, 1, 2, -1], [[-1, -1]], [1])",
    "_simplex([[1, 1], [-1, 1], [0, 1], [-1, 0]], [5, 1, 2, -1], [[-1, -1]], [1], dual=True)",
    "_simplex([[]], [], [[1]], [0])",
    "linprog([1, 1, -2], [[7, 4, -7], [3, -1, 10]], [3, 6])",
    "linprog([1, 1, -2], [[7, 4, -7], [3, -1, 10]], [3, 6], [[-9, 1, 0]], [1])",
    "linprog([1, 1, -2], [[7, 4, -7], [3, -1, 10]], [3, 6], bounds=[(0, None), (0, None), (None, S.Half)])",
    "linprog([1, -1], [[1, 1]], [2], bounds={1: (None, None)})",
    "linprog([1, -1], [[1, 1]], [5], bounds={1: (3, None)})",
    "_primal_dual(Matrix([[1, -1, 1], [1, 1, 2]]))",
    "_primal_dual([[[2, 4], [6, 2]], [6, 4], [[3, 2]], [0]])",
]


# PR #28105: zero values are native S.Zero, and infeasibility is proved
# rather than inferred from oscillation. These are exact master snapshots;
# unrelated srepr-order changes in _primal_dual remain on 1.14.
ADOPTIONS = json.loads((Path(__file__).parent / "data/simplex_master.json").read_text())


@pytest.mark.parametrize("case", CASES)
def test_matches_sympy(case):
    expected = run(sympy, case)
    if case in ADOPTIONS:
        reviewed = ADOPTIONS[case]
        assert repr(expected) == reviewed["1.14"]
        assert repr(run(sympy_bela, case)) == reviewed["master"]
    else:
        assert run(sympy_bela, case) == display_expected(__name__, expected)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_linprog_sparse_bounds_consumed_in_place(lib):
    linprog = importlib.import_module(lib.__name__ + ".solvers.simplex").linprog
    bounds = {0: (-2, 3), 1: (1, 2)}
    assert linprog([-1, -2], [[1, 1]], [3], bounds=bounds) == (-5, [1, 2])
    assert bounds == {}
    bounds = {7: (0, 1)}
    with pytest.raises(IndexError, match="list assignment index out of range"):
        linprog([-1, -2], [[1, 1]], [3], bounds=bounds)
    assert bounds == {}
