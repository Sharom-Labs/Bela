"""Continuous fuzz seed 163 case 194: equal-degree factorization of a polynomial
that has no factor of the claimed degree (#105)."""

import pytest
from hypothesis import given
from hypothesis import strategies as st


@pytest.mark.parametrize(
    "f,n,p",
    [
        ([1, 1, 1], 1, 2),  # irreducible quadratic over GF(2)
        ([1, 0, 1], 1, 3),  # irreducible quadratic over GF(3)
        ([1, 1, 0, 1], 2, 2),  # irreducible cubic: degree not a multiple of 2
        ([1, 1, 1], 0, 2),
    ],
)
def test_input_without_factors_of_the_claimed_degree_raises(f, n, p):
    # SymPy recurses until RecursionError on the first three.
    from sympy_bela.sympy.polys.domains import ZZ
    from sympy_bela.sympy.polys.galoistools import gf_edf_shoup

    with pytest.raises(ValueError):
        gf_edf_shoup(f, n, p, ZZ)


@given(
    st.sampled_from([2, 3, 5, 7]).flatmap(
        lambda p: st.tuples(
            st.just(p), st.sets(st.integers(0, p - 1), min_size=1, max_size=p)
        )
    )
)
def test_product_of_distinct_linear_factors_splits_into_them(case):
    from sympy_bela.sympy.polys.domains import ZZ
    from sympy_bela.sympy.polys.galoistools import gf_edf_shoup, gf_from_int_poly, gf_mul

    p, roots = case
    f = [1]
    for r in roots:
        f = gf_mul(f, gf_from_int_poly([1, -r], p), p, ZZ)
    expected = sorted(gf_from_int_poly([1, -r], p) for r in roots)
    assert sorted(gf_edf_shoup(f, 1, p, ZZ)) == expected


@pytest.mark.parametrize(
    "f,n,p",
    [
        ([1, 1, 0], 1, 2),  # x*(x + 1) over GF(2)
        ([1, 0, 0, 0, 0, 1], 1, 2),
        ([1, 0, 1, 1, 1, 1, 1], 2, 2),  # degree-2 factors over GF(2)
        ([1, 3, 0, 4, 2], 1, 5),
    ],
)
def test_valid_splits_match_the_reference(f, n, p, stored_sympy_reference):
    from sympy_bela.sympy.polys.domains import ZZ
    from sympy_bela.sympy.polys.galoistools import gf_ddf_shoup, gf_edf_shoup

    def reference():
        from sympy.polys.domains import ZZ
        from sympy.polys.galoistools import gf_ddf_shoup, gf_edf_shoup

        return [
            [
                [int(c) for c in g],
                [[int(c) for c in h] for h in gf_edf_shoup(g, n, p, ZZ)],
            ]
            for g, d in gf_ddf_shoup(f, p, ZZ)
            if d == n
        ]

    expected = stored_sympy_reference(
        "[[g, gf_edf_shoup(g, n, p, ZZ)] for g, d in gf_ddf_shoup(f, p, ZZ) if d == n]",
        {"f": f, "n": n, "p": p},
        reference,
    )
    assert [g for g, d in gf_ddf_shoup(f, p, ZZ) if d == n] == [g for g, _ in expected]
    for g, factors in expected:
        assert gf_edf_shoup(g, n, p, ZZ) == factors
