"""Continuous fuzz seed 193 case 41: ecm(0), whose trial division never ends (#111)."""

import pytest


def test_zero_raises():
    from sympy_bela.sympy.ntheory import ecm

    with pytest.raises(ValueError, match="zero"):
        ecm(0)
    with pytest.raises(ValueError, match="zero"):
        ecm(0, max_curve=1)


@pytest.mark.parametrize("n", [25645121643901801, 9804659461513846513])
def test_other_inputs_factor(n, stored_sympy_reference):
    from sympy_bela.sympy.ntheory import ecm

    def reference():
        from sympy.ntheory import ecm

        return sorted(int(p) for p in ecm(n))

    assert sorted(ecm(n)) == stored_sympy_reference(
        "sorted(ecm(n))", {"n": n}, reference
    )
