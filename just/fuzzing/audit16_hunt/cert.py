"""Exact finite fibers, similarity/rank, and one-sided flat germs."""

from collections import Counter
from math import factorial, prod

import sympy as S

from just.fuzzing.hunt15_hunt.cert import Unproved, check, wire

from .cases import matrix_input

MATRIX_OPS = ("eigenvals", "eigenvects", "jordan_form", "diagonalize")
DISCRETE_OPS = ("summation", "sumdo", "product", "proddo")


def matrix_wire(m, a):
    return S.Matrix(a.rows, a.cols, [wire(m, e) for e in a])


def matrix_certificate(m, c, value):
    a = matrix_input(S, c)
    alg = Counter()
    geo = Counter()
    for v, n in c["blocks"]:
        alg[v] += n
        geo[v] += 1
    op = c["op"]
    if op == "eigenvals":
        for result in value:
            check(
                {wire(m, k): int(v) for k, v in result.items()} == alg,
                "eigenvalues or algebraic multiplicities differ from construction",
            )
        return "constructed characteristic factors, with and without simplify"
    if op == "eigenvects":
        got = Counter()
        for ev, count, basis in value:
            ev = wire(m, ev)
            check(
                ev not in got and alg.get(ev) == count,
                "invalid eigenvalue or multiplicity",
            )
            got[ev] = int(count)
            check(len(basis) == geo[ev], "incomplete eigenspace")
            cols = S.Matrix.hstack(*(matrix_wire(m, v) for v in basis))
            check(
                a * cols == ev * cols and cols.rank() == len(basis),
                "invalid eigenbasis",
            )
        check(got == alg, "missing eigenvalue")
        return "exact independent eigenspace dimension, rank and residual"
    p, j = (matrix_wire(m, q) for q in value)
    check(p.shape == a.shape and j.shape == a.shape, "wrong matrix dimensions")
    check(
        p.det() != 0 and a * p == p * j, "singular basis or nonzero similarity residual"
    )
    check(
        all(
            j[i, k] == 0
            for i in range(j.rows)
            for k in range(j.cols)
            if k != i and (op == "diagonalize" or k != i + 1)
        ),
        "invalid form structure",
    )
    size = 1
    blocks = []
    for i in range(j.rows):
        if i + 1 < j.rows and j[i, i + 1] != 0:
            check(
                j[i, i + 1] == 1 and j[i, i] == j[i + 1, i + 1], "invalid Jordan link"
            )
            size += 1
        else:
            blocks.append((j[i, i], size))
            size = 1
    check(
        sorted(blocks) == sorted(map(tuple, c["blocks"])),
        "wrong block sizes or eigenvalues",
    )
    return "exact nonsingular similarity and constructed Jordan block multiset"


def discrete_expected(c, upper):
    lo, a = c["lower"], c["a"]
    model = c["model"]
    if model == "phase":
        # (-j-a)^(p/2) = i^p * (j+a)^(p/2), p odd and j+a>0.
        positive = S.Integer(factorial(upper + a) // factorial(lo + a - 1))
        return S.I ** (c["numer"] * (upper - lo + 1)) * positive ** S.Rational(
            c["numer"], 2
        )
    if model == "polynomial":
        terms = [k * k + a * k + 1 for k in range(lo, upper + 1)]
    elif model == "alternating":
        terms = [(-1) ** k for k in range(lo, upper + 1)]
    elif model == "dependent":
        terms = [(upper + 1) ** k for k in range(lo, upper + 1)]
    else:
        terms = [S.Rational(k + a + 1, k + a) for k in range(lo, upper + 1)]
    return (sum if c["op"] in ("summation", "sumdo") else prod)(terms)


def essential_certificate(m, c, result):
    # Set t=exp(-a/|x|^p). For every j>=0, t <= j! |x|^(p*j)/a^j;
    # bounded sine and Taylor remainders (after division) are O(t).
    want = {
        "flat": S.S.Zero,
        "oscillatory": S.S.Zero,
        "exp": S.S.One,
        "cos": -S.S.Half,
        "sin": -S.Rational(1, 6),
    }[c["model"]]
    if c["op"] == "limit":
        check(wire(m, result) == want, f"exact limit is {want}")
    else:
        o = result.getO()
        if o is None or o.expr != o.variables[0] ** c["order"]:
            # A bound in a growing exponential scale does not determine
            # the requested ordinary power jet. It need not be a false bound.
            raise Unproved("no ordinary remainder at the requested order")
        check(
            tuple(map(str, o.variables)) == ("x",)
            and tuple(map(str, o.point)) == ("0",),
            "remainder at wrong center or variable",
        )
        check(wire(m, result.removeO()) == want, f"exact power jet is {want}")
    return "Taylor remainder in the exponential coordinate and factorial flatness bound"
