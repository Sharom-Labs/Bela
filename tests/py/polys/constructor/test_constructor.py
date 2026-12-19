"""``construct_domain`` against SymPy's: the same domain and the same
elements (by ``repr``), for lists, dicts and single coefficients."""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # #30015/#30765 infer EX for these nonfinite coefficients. Keep all
    # original cases and their exact 1.14 outcomes below.
    *[
        f"construct_domain([{e}])"
        for e in (
            "oo*I",
            "-oo*I",
            "atan(I)",
            "acot(I)",
            "asin(oo)",
            "sqrt(-oo)",
            "oo",
            "-oo",
            "zoo",
            "nan",
        )
    ],
    "construct_domain([1, 2, 3])",
    "construct_domain([1, 2, 3], field=True)",
    "construct_domain([S.Half, S(2)])",
    "construct_domain([3.14, I, S.Half])",
    "construct_domain([1, I/2])",
    "construct_domain([7, S.Half, sqrt(2)], extension=True)",
    "construct_domain([1, sqrt(2)])",
    "construct_domain([2*x, 3*y])",
    "construct_domain([x/2, I])",
    "construct_domain([2/x, 3.5])",
    "construct_domain({(1,): sin(y)}, composite=False)",
    "construct_domain({(1, 0): y})",
    "construct_domain({})",
    "construct_domain(S(2)/3)",
    "construct_domain(x + pi)",
]


def run(M, c):
    ns = public(M)
    ns["x"], ns["y"] = M.symbols("x y")
    try:
        K, els = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    if type(els) is dict:
        els = sorted((k, repr(v)) for k, v in els.items())
    elif type(els) is list:
        els = [repr(v) for v in els]
    else:
        els = repr(els)
    return (repr(K), els)


MASTER = json.loads(
    (
        Path(__file__).resolve().parent / "data/constructor_nonfinite_master.json"
    ).read_text()
)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    if src in MASTER:
        adopted = MASTER[src]
        assert list(expected) == adopted["sympy114"]
        assert list(run(sympy_bela, src)) == adopted["master"]
    else:
        assert run(sympy_bela, src) == expected
