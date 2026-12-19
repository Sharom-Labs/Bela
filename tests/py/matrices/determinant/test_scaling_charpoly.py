"""charpoly/det of polynomial matrices with Berkowitz sums accumulated in
place (`Dom::dot`), against SymPy: a fixed-seed fuzz over ZZ, QQ, ZZ[x, y]
and QQ[x], plus the scaling benchmark's symbolic sweep.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

ENTRIES = {
    "ZZ": ["0", "1", "-2", "3", "7"],
    "QQ": ["0", "S(1)/2", "-3", "S(5)/7"],
    "ZZ[x,y]": ["0", "x", "y", "x*y - 1", "x**2 + 2", "3*y - x", "1"],
    "QQ[x]": ["0", "x/2", "S(3)/4", "x**2 - S(1)/3", "x + 1"],
}


def _cases():
    rng = random.Random(20261102)
    cases = []
    stored = set()
    for domain, entries in ENTRIES.items():
        for _ in range(20):
            n = rng.randint(1, 6)
            rows = [[rng.choice(entries) for _ in range(n)] for _ in range(n)]
            m = "Matrix([" + ", ".join("[" + ", ".join(r) + "]" for r in rows) + "])"
            cases.append(f"{m}.charpoly(t).as_expr()")
            det = f"{m}.det(method='berkowitz')"
            cases.append(det)
            # The reference's largest polynomial determinants dominate this
            # grid. Keep the smaller and non-polynomial cases live on both sides.
            if n == 6 and domain in {"ZZ[x,y]", "QQ[x]"}:
                stored.add(det)
    for n in (2, 5, 9):
        cases.append(
            f"Matrix({n}, {n}, lambda i, j: (i + 1)*x - j if i <= j else y).charpoly(t).as_expr()"
        )
    return cases, stored


CASES, STORED_DETERMINANTS = _cases()


def run(M, src):
    ns = {"S": M.S, "Matrix": M.Matrix}
    ns["x"], ns["y"], ns["t"] = M.symbols("x y t")
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ["error", type(e).__name__, str(e)]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, stored_sympy_reference):
    actual = run(sympy_bela, src)
    if src in STORED_DETERMINANTS:
        expected = stored_sympy_reference(
            "srepr of a Berkowitz determinant with plain symbols x, y, t",
            {"source": src},
            lambda: run(sympy, src),
        )
    else:
        expected = run(sympy, src)
    assert actual == expected
