"""Modular equations over the integers: Mod(x, m) lies in [0, m) or (m, 0]."""

import sympy_bela.sympy as s
from hypothesis import example, given
from hypothesis import strategies as st


@given(
    m=st.integers(-7, 7).filter(lambda m: abs(m) > 1),
    r=st.integers(-8, 8),
)
@example(m=3, r=-1)
@example(m=-3, r=1)
@example(m=-3, r=-2)
def test_mod_solution_set_matches_brute_force(m, r):
    x = s.Symbol("x")
    sol = s.solveset(s.Mod(x, m) - r, x, s.S.Integers)
    for k in range(-3 * abs(m), 3 * abs(m) + 1):
        assert (k in sol) == (k % m == r)
