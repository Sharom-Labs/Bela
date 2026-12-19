"""Maximal orders and prime decomposition against SymPy: the Round Two
basis and discriminant, and the prime ideals above small primes (their
reprs)."""

import copy
import importlib
import json
from fractions import Fraction
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import Poly, cos, pi, sqrt, symbols
from sympy_bela.sympy.polys.domains import QQ
from sympy_bela.sympy.polys.numberfields.basis import nilradical_mod_p, round_two
from sympy_bela.sympy.polys.numberfields.primes import (
    PrimeIdeal,
    prime_decomp,
    prime_valuation,
)
from sympy_bela.sympy.polys.polyerrors import CoercionFailed

POLYS = [
    "x**2 - 5",
    "x**2 + 7",
    "x**2 - 35",
    "x**3 + x**2 - 2*x + 8",
    "x**3 + 15*x**2 - 9*x + 13",
    "x**3 - 2",
    "cyclotomic_poly(7, x)",
    "cyclotomic_poly(12, x)",
    "x**4 - 10*x**2 + 1",
    "x**4 + 3*x + 3",
]


HNF_ADOPTIONS = json.loads(
    Path(__file__).with_name("hnf_modulus_adoptions.json").read_text()
)


def expected(f, code):
    old = _run(sympy, f, code)
    if f == "x**4 + 3*x + 3" and code in HNF_ADOPTIONS:
        row = HNF_ADOPTIONS[code]
        assert old == row["1.14"]
        # #30726 restores the integral basis. The p=5 master assertion
        # regression is rejected; independent quotient-field certificates
        # below (test_corrected_quartic_order_and_two_residue_fields_at_five)
        # verify the native result.
        return row["native"]
    return old


def _run(mod, f, code):
    basis = importlib.import_module(mod.__name__ + ".polys.numberfields.basis")
    primes = importlib.import_module(mod.__name__ + ".polys.numberfields.primes")
    x = mod.Symbol("x")
    try:
        T = mod.Poly(eval(f, {"x": x, "cyclotomic_poly": mod.cyclotomic_poly}), x)
        ZK, dK = basis.round_two(T)
        ns = {"T": T, "ZK": ZK, "dK": dK, "prime_decomp": primes.prime_decomp}
        return repr(eval(code, ns))
    except Exception as e:  # noqa: BLE001 - the error is part of the result
        return type(e).__name__


@pytest.mark.parametrize("f", POLYS)
def test_round_two(f):
    for code in ("dK", "ZK", "ZK.QQ_matrix", "ZK.denom", "ZK.mult_tab()"):
        assert _run(sympy_bela, f, code) == expected(f, code), code


@pytest.mark.parametrize("f", POLYS)
@pytest.mark.parametrize("p", [2, 3, 5, 7, 11])
def test_prime_decomp(f, p):
    code = f"[(P, P.e, P.f, P.alpha, P.test_factor()) for P in prime_decomp({p}, T, ZK=ZK, dK=dK)]"
    assert _run(sympy_bela, f, code) == expected(f, code)


def test_nilradical_mod_p_of_round_two_order():
    x = symbols("x")
    zk, _ = round_two(Poly(x**3 - 2, x))
    assert zk.parent.T == Poly(x**3 - 2, x)
    radical = nilradical_mod_p(zk, 2)
    assert radical.parent is zk
    assert radical.matrix.domain == zk.matrix.domain


def test_round_two_rejects_reducible_and_multivariate():
    x, y = symbols("x y")
    message = "Round 2 requires an irreducible univariate polynomial over ZZ or QQ."
    for polynomial in (Poly(x**2 - 1, x), Poly(x + y, x, y)):
        with pytest.raises(ValueError) as caught:
            round_two(polynomial)
        assert str(caught.value) == message


def prime_fixture():
    x = symbols("x")
    zk, dk = round_two(Poly(x**3 - 2, x))
    return zk, prime_decomp(2, ZK=zk, dK=dk)[0]


def test_prime_views_arithmetic_and_constructor():
    zk, prime = prime_fixture()
    assert prime.ZK is zk
    assert (prime.p, prime.e, prime.f) == (2, 3, 1)
    assert prime**0 is zk
    assert prime**1 is prime
    assert str(prime) == "(2, x)"
    assert repr(prime) == "[ (2, x) e=3, f=1 ]"
    assert prime.repr(just_gens=True) == "(2, x)"
    same = PrimeIdeal(zk, prime.p, prime.alpha, prime.f, prime.e)
    assert same == prime
    # Preserve this pre-existing numerical failure; this unit is not a fix.
    for operation in (
        lambda: prime.valuation(prime.as_submodule()),
        lambda: prime_valuation(prime.as_submodule(), prime),
    ):
        with pytest.raises(CoercionFailed) as caught:
            operation()
        assert str(caught.value) == "can't convert 1/2 of type QQ to ZZ"


def test_prime_copy_contract():
    _, prime = prime_fixture()
    for operation in (copy.copy, copy.deepcopy):
        with pytest.raises(TypeError, match="cannot pickle"):
            operation(prime)


# #30726: a valid lattice determinant bound in Round Two enlargement.
def exact_determinant(matrix):
    rows = [[Fraction(value) for value in row] for row in matrix]
    determinant = Fraction(1)
    for column in range(len(rows)):
        pivot = next(index for index in range(column, len(rows)) if rows[index][column])
        if pivot != column:
            rows[column], rows[pivot] = rows[pivot], rows[column]
            determinant = -determinant
        value = rows[column][column]
        determinant *= value
        for index in range(column + 1, len(rows)):
            factor = rows[index][column] / value
            rows[index] = [
                a - factor * b for a, b in zip(rows[index], rows[column], strict=True)
            ]
    return determinant


def tensor_gram(left, right):
    return [
        [a * b for a in row_left for b in row_right]
        for row_left in left
        for row_right in right
    ]


def test_discriminants_against_independent_integral_trace_grams():
    # Integral basis (1,sqrt(2)) has discriminant 8. The two other bases
    # are (1,(1+sqrt(5))/2), discriminant 5, and (1,b,b²), discriminant 49,
    # with b³+b²-2b-1=0. Newton sums give the latter traces 3,-1,5,-4,13.
    # Coprime field discriminants imply these tensor bases are maximal.
    quadratic = [[2, 0], [0, 4]]
    golden = [[2, 1], [1, 3]]
    cubic = [[3, -1, 5], [-1, 5, -4], [5, -4, 13]]
    assert exact_determinant(quadratic) == 8
    assert exact_determinant(golden) == 5
    assert exact_determinant(cubic) == 49
    for generator, gram, expected in [
        (sqrt(5), golden, 1600),
        (2 * cos(2 * pi / 7), cubic, 1229312),
    ]:
        certificate = exact_determinant(tensor_gram(quadratic, gram))
        assert certificate == expected
        assert QQ.algebraic_field(sqrt(2), generator).discriminant() == certificate


def test_corrected_quartic_order_and_two_residue_fields_at_five():
    # An independent exact model of O with basis 1,a,a²,(1+4a+2a²+a³)/5,
    # a⁴+3a+3=0. It verifies the two native p=5 ideals despite master's
    # AssertionError. No native/SymPy matrix or finite-field routine is used.
    basis = [[Fraction(int(i == j)) for i in range(4)] for j in range(3)] + [
        [Fraction(v, 5) for v in [1, 4, 2, 1]]
    ]

    def multiply(left, right):
        coefficients = [Fraction(0)] * 7
        for i, a in enumerate(left):
            for j, b in enumerate(right):
                coefficients[i + j] += a * b
        for i in range(6, 3, -1):
            coefficients[i - 3] -= 3 * coefficients[i]
            coefficients[i - 4] -= 3 * coefficients[i]
        return coefficients[:4]

    def integral_coordinates(value):
        v0, v1, v2, v3 = value
        result = [v0 - v3, v1 - 4 * v3, v2 - 2 * v3, 5 * v3]
        assert all(v.denominator == 1 for v in result)
        return [int(v) for v in result]

    products = [[integral_coordinates(multiply(a, b)) for b in basis] for a in basis]
    traces = [sum(products[i][j][j] for j in range(4)) for i in range(4)]
    gram = [
        [sum(c * t for c, t in zip(value, traces, strict=True)) for value in row]
        for row in products
    ]
    assert exact_determinant(gram) == 189
    assert 256 * 3**3 - 27 * 3**4 == 189 * 5**2

    def reduced_rows(rows):
        rows = [[v % 5 for v in row] for row in rows]
        rank = 0
        pivots = []
        for column in range(4):
            pivot = next((i for i in range(rank, len(rows)) if rows[i][column]), None)
            if pivot is None:
                continue
            rows[rank], rows[pivot] = rows[pivot], rows[rank]
            inv = pow(rows[rank][column], -1, 5)
            rows[rank] = [v * inv % 5 for v in rows[rank]]
            for i in range(len(rows)):
                if i != rank:
                    factor = rows[i][column]
                    rows[i] = [
                        (a - factor * b) % 5
                        for a, b in zip(rows[i], rows[rank], strict=True)
                    ]
            pivots.append(column)
            rank += 1
        return rows[:rank], pivots

    # The literal native prime generators, also checked by the unchanged
    # public prime-decomposition operations in test_prime_decomp's reviewed map.
    generators = [
        [Fraction(v, 5) for v in [1, 19, 17, 6]],
        list(map(Fraction, [3, 2, 0, 1])),
    ]
    ideals = []
    for generator in generators:
        rows, pivots = reduced_rows(
            [integral_coordinates(multiply(generator, b)) for b in basis]
        )
        assert len(pivots) == 2  # O/I has exactly 5² elements.
        ideals.append(rows)
        free = [i for i in range(4) if i not in pivots]

        def quotient(value, rows=rows, pivots=pivots, free=free):
            value = value[:]
            for row, pivot in zip(rows, pivots, strict=True):
                factor = value[pivot]
                value = [(a - factor * b) % 5 for a, b in zip(value, row, strict=True)]
            return tuple(value[i] for i in free)

        # Every nonzero pair in the two-dimensional quotient has nonzero
        # product: each quotient is the field F_25, so both ideals are prime.
        nonzero = [(a, b) for a in range(5) for b in range(5) if a or b]
        for left in nonzero:
            for right in nonzero:
                value = [0] * 4
                for i, a in zip(free, left, strict=True):
                    for j, b in zip(free, right, strict=True):
                        value = [
                            v + a * b * c
                            for v, c in zip(value, products[i][j], strict=True)
                        ]
                assert quotient(value) != (0, 0)
    assert len(reduced_rows(ideals[0] + ideals[1])[1]) == 4
    # Distinct comaximal norm-25 primes containing 5O: CRT gives product
    # index 25² = [O:5O], hence their product is exactly 5O (both e=1).
