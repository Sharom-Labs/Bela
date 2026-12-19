"""Matrix.inv() of polynomial matrices through SymPy's `inv_den` route
(fraction-free elimination in the ring, one division at the end), against
SymPy: a fixed-seed fuzz over ZZ[a], ZZ[a, b] and QQ[a], with singular
matrices, plus the scaling benchmark's symbolic sweep.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

ENTRIES = {
    "ZZ[a]": ["0", "0", "1", "-2", "a", "a + 1", "a**2 - 3", "2*a"],
    "ZZ[a,b]": ["0", "0", "1", "a", "b", "a*b - 1", "a - b", "3"],
    "QQ[a]": ["0", "1", "S(1)/2", "a/3", "S(2)/5*a + 1", "a**2"],
}


def _cases():
    rng = random.Random(20261101)
    cases = []
    for entries in ENTRIES.values():
        for _ in range(25):
            n = rng.randint(1, 4)
            rows = [[rng.choice(entries) for _ in range(n)] for _ in range(n)]
            if n > 1 and rng.random() < 0.2:
                rows[-1] = list(rows[0])  # singular
            cases.append(
                "Matrix(["
                + ", ".join("[" + ", ".join(r) + "]" for r in rows)
                + "]).inv()"
            )
    for n in (2, 4, 7):
        cases.append(
            f"Matrix({n}, {n}, lambda i, j: (a if i == j else 0) + (1 if abs(i - j) == 1 else 0)"
            f" + (b if i + j == {n} - 1 else 0)).inv()"
        )
    return cases


CASES = _cases()


def run(M, src):
    ns = {"S": M.S, "Matrix": M.Matrix}
    ns["a"], ns["b"] = M.symbols("a b")
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
