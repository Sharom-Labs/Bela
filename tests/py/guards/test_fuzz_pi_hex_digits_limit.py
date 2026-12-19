"""Continuous fuzz seed 173 case 201: pi_hex_digits at a position no
computation reaches (#113)."""

import pytest


@pytest.mark.parametrize(
    "args", [(50000000000000000000,), (2**64,), (2**53 + 1,), (1, 2**33), (1, 2**70)]
)
def test_unreachable_positions_raise_overflow(args):
    from sympy_bela.sympy.ntheory.bbp_pi import pi_hex_digits

    with pytest.raises(OverflowError):
        pi_hex_digits(*args)


@pytest.mark.parametrize("args", [(0,), (1,), (10000, 14), (0, 32), (0, 0), (12345, 3)])
def test_reachable_positions_match_the_reference(args, stored_sympy_reference):
    from sympy_bela.sympy.ntheory.bbp_pi import pi_hex_digits

    def reference():
        from sympy.ntheory.bbp_pi import pi_hex_digits

        return pi_hex_digits(*args)

    expected = stored_sympy_reference("pi_hex_digits(*args)", {"args": args}, reference)
    assert pi_hex_digits(*args) == expected


def test_negative_position_raises():
    from sympy_bela.sympy.ntheory.bbp_pi import pi_hex_digits

    with pytest.raises(ValueError):
        pi_hex_digits(-1)
