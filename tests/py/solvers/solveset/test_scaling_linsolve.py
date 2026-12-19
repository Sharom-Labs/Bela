"""linsolve through SymPy's sparse elimination order (`sdm_irref`) on
canonical domains, against SymPy: a fixed-seed fuzz of square, rectangular,
rank-deficient and inconsistent systems over QQ, QQ(a, b) and QQ<sqrt(2)>,
plus the symbolic tridiagonal sweep from the scaling benchmark.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

COEFFS = {
    "QQ": ["0", "0", "1", "-1", "2", "-3", "S(1)/2", "S(-5)/3", "7"],
    "QQ(a,b)": ["0", "0", "1", "a", "-a", "b", "a + 1", "a*b - 2", "1/a", "S(2)/3*b"],
    "QQ<sqrt(2)>": ["0", "0", "1", "-2", "sqrt(2)", "1 - sqrt(2)", "S(3)/2*sqrt(2)"],
}


def _cases():
    rng = random.Random(20261101)
    cases = []
    for coeffs in COEFFS.values():
        for _ in range(30):
            nrows, nvars = rng.randint(1, 6), rng.randint(1, 6)
            eqs = []
            for _ in range(nrows):
                terms = [f"({rng.choice(coeffs)})*v{j}" for j in range(nvars)]
                terms.append(f"({rng.choice(coeffs)})")
                eqs.append(" + ".join(terms))
            if rng.random() < 0.3 and len(eqs) > 1:
                # A dependent (or, with another constant, inconsistent) row.
                k = rng.choice(coeffs[2:])
                const = rng.choice(["0", "1"])
                eqs.append(f"({k})*({eqs[0]}) + ({eqs[1]}) + {const}")
            syms = ", ".join(f"v{j}" for j in range(nvars))
            cases.append(f"([{', '.join(eqs)}], ({syms},))")
    for n in (2, 5, 9, 16):
        eqs = [
            f"a*v{i}"
            + (f" + v{i - 1}" if i else "")
            + (f" + v{i + 1}" if i + 1 < n else "")
            + " - 1"
            for i in range(n)
        ]
        syms = ", ".join(f"v{j}" for j in range(n))
        cases.append(f"([{', '.join(eqs)}], ({syms},))")
    return cases


CASES = _cases()


def run(M, src):
    ns = {"S": M.S, "sqrt": M.sqrt}
    ns["a"], ns["b"] = M.symbols("a b")
    ns.update(zip([f"v{j}" for j in range(16)], M.symbols("v0:16"), strict=True))
    try:
        eqs, syms = eval(src, ns)
        return M.srepr(M.linsolve(eqs, syms))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
