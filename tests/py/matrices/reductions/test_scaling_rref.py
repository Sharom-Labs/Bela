"""Matrix.rref() of dense rational matrices by multimodular elimination
(the unique reduced form from images modulo word-size primes, verified
exactly), against SymPy's elimination over QQ: a fixed-seed fuzz over full,
low-rank and dependent matrices, and the scaling benchmark's sweep.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _rows(rng):
    r, c = rng.randint(6, 14), rng.randint(6, 14)
    rank = rng.randint(1, min(r, c))
    if rng.random() < 0.4:
        # low rank: a sum of rank-one products
        rows = [[sympy.S(0)] * c for _ in range(r)]
        for _ in range(rank):
            u = [rng.randint(-5, 5) for _ in range(r)]
            v = [
                sympy.Rational(rng.randint(-9, 9), rng.randint(1, 7)) for _ in range(c)
            ]
            for i in range(r):
                for j in range(c):
                    rows[i][j] += u[i] * v[j]
        return rows
    rows = [
        [
            sympy.Rational(rng.randint(-50, 50), rng.randint(1, 30))
            if rng.random() < 0.8
            else sympy.S(0)
            for _ in range(c)
        ]
        for _ in range(r)
    ]
    if rng.random() < 0.3:
        rows[rng.randrange(r)] = [2 * x for x in rows[0]]
    if rng.random() < 0.3:
        for i in range(r):
            rows[i][rng.randrange(c)] = sympy.S(0)
    if rng.random() < 0.2:
        # integer entries (SymPy's fraction-free ZZ route)
        rows = [[sympy.Integer(int(x * 30)) for x in row] for row in rows]
    return rows


def _cases():
    rng = random.Random(20261101)
    cases = [[[str(x) for x in row] for row in _rows(rng)] for _ in range(60)]
    for n in (8, 16, 32):
        cases.append(
            [
                [
                    str(sympy.Rational((i + 2) ** 2 - 3 * j, j + i + 1))
                    for j in range(n + 1)
                ]
                for i in range(n)
            ]
        )
    return cases


def run(M, rows):
    m = M.Matrix([[M.Rational(x) for x in row] for row in rows])
    return M.srepr(m.rref())


@pytest.mark.parametrize("rows", _cases())
def test_same_as_sympy(rows):
    assert run(sympy_bela, rows) == run(sympy, rows)


def test_identity_and_zero():
    for M in (sympy_bela, sympy):
        assert M.eye(9).rref() == (M.eye(9), (0, 1, 2, 3, 4, 5, 6, 7, 8))
        assert M.zeros(9, 10).rref() == (M.zeros(9, 10), ())
