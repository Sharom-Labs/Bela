"""Continuous fuzz seed 141 case 114 and seed 12 case 166: number-field
routines with a residue characteristic of zero or one (#106)."""

import pytest
from sympy_bela.sympy.polys.polyerrors import NotInvertible

# Composites raise SymPy's NotInvertible ("zero divisor"); SymPy itself
# returns a meaningless module for 4 and hangs on 2**70.
CHARACTERISTICS = [
    (1, ValueError),
    (-1, ValueError),
    (-2, ValueError),
    (-3, ValueError),
    (4, NotInvertible),
    (6, NotInvertible),
    (9, NotInvertible),
    (2**70, NotInvertible),
]


@pytest.mark.parametrize("p,error", [(0, ValueError), *CHARACTERISTICS])
def test_nilradical_rejects_a_characteristic_that_is_not_prime(p, error):
    from sympy_bela.sympy import Poly, Symbol
    from sympy_bela.sympy.polys.numberfields.basis import nilradical_mod_p, round_two

    x = Symbol("x")
    zk = round_two(Poly(x**3 - 2))[0]
    with pytest.raises(error):
        nilradical_mod_p(zk, p)


@pytest.mark.parametrize("p,error", CHARACTERISTICS)
@pytest.mark.parametrize("t", ["x**3 - 2", "x**2 + 3"])
def test_prime_decomp_rejects_a_characteristic_that_is_not_prime(p, error, t):
    # SymPy hangs on 1 and -1, and for x**2 + 3 decomposes 4 into a "prime"
    # ideal before failing an assertion.
    from sympy_bela.sympy import Poly, Symbol, sympify
    from sympy_bela.sympy.polys.numberfields.primes import prime_decomp

    x = Symbol("x")
    with pytest.raises(error):
        prime_decomp(p, Poly(sympify(t), x))


def test_valid_characteristics_still_decompose(stored_sympy_reference):
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy.polys.numberfields.primes import prime_decomp

    def outcomes(m, decomp):
        x = m.Symbol("x")
        try:
            decomp(0, m.Poly(x))
            zero = "returned"
        except ZeroDivisionError:
            zero = "ZeroDivisionError"
        return [zero, [str(P) for P in decomp(2, m.Poly(x**3 - 2))]]

    def reference():
        import sympy
        from sympy.polys.numberfields.primes import prime_decomp

        return outcomes(sympy, prime_decomp)

    expected = stored_sympy_reference(
        "[prime_decomp(0, Poly(x)) raises ZeroDivisionError,"
        " [str(P) for P in prime_decomp(2, Poly(x**3 - 2))]]",
        {},
        reference,
    )
    assert expected[0] == "ZeroDivisionError"
    assert outcomes(sympy_bela, prime_decomp) == expected
